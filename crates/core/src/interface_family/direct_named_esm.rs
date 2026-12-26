//! Additional opt-in indexed authority for a single explicit relative named
//! TypeScript import. Uses only canonical signature/coordinate facts and
//! already-materialized relations; not a new module resolver or a source read.
use super::{compiler_free, Evidence};
use crate::{GraphFile, LocalEdge, LocalGraph, LocalNode, Node};
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};

const IMPORT_BYTES: usize = 512;

#[derive(Clone, Copy)]
struct Binding<'a> {
    original: &'a str,
    local: &'a str,
    module: &'a str,
    local_offset: u32,
}

struct Tokens<'a> {
    text: &'a str,
    pos: usize,
}
impl<'a> Tokens<'a> {
    fn space(&mut self) {
        while self.text.as_bytes().get(self.pos).is_some_and(|b|matches!(*b,b' '|b'\t')) {
            self.pos += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.space();
        self.text.as_bytes().get(self.pos).copied()
    }
    fn punct(&mut self, value: u8) -> Option<()> {
        if self.peek()? != value { return None; }
        self.pos += 1;
        Some(())
    }
    fn ident(&mut self) -> Option<(&'a str,u32)> {
        self.space();
        let start = self.pos;
        let first = *self.text.as_bytes().get(start)?;
        if !first.is_ascii_alphabetic() && !matches!(first,b'_'|b'$') { return None; }
        self.pos += 1;
        while self.text.as_bytes().get(self.pos).is_some_and(|b|b.is_ascii_alphanumeric() || matches!(*b,b'_'|b'$')) {
            self.pos += 1;
        }
        Some((&self.text[start..self.pos],u32::try_from(start).ok()?))
    }
    fn keyword(&mut self, value: &str) -> Option<()> {
        (self.ident()?.0 == value).then_some(())
    }
    fn module(&mut self) -> Option<&'a str> {
        let quote = self.peek()?;
        if !matches!(quote,b'\''|b'"') { return None; }
        self.pos += 1;
        let start = self.pos;
        while let Some(&b) = self.text.as_bytes().get(self.pos) {
            if b == quote {
                let name = &self.text[start..self.pos];
                self.pos += 1;
                return (name.starts_with("./") || name.starts_with("../")).then_some(name);
            }
            if !(b.is_ascii_alphanumeric() || matches!(b,b'.'|b'/'|b'-'|b'_')) {return None;}
            self.pos += 1;
        }
        None
    }
}
/// Restrict this reader to one explicit named binding, optionally statement-
/// level type-only and alias. The stored import signature is an indexed fact;
/// no source bytes or signatures are returned to the user.
fn parse_import(text: &str) -> Option<Binding<'_>> {
    if text.len()>IMPORT_BYTES || !text.is_ascii() ||
        text.bytes().any(|b|b.is_ascii_control() && b!=b'\t') { return None; }
    let mut t = Tokens{text,pos:0};
    t.keyword("import")?;
    if t.peek()? != b'{' { t.keyword("type")?; }
    t.punct(b'{')?;
    let (original, at)=t.ident()?;
    let (local, local_offset)=if matches!(t.peek()?,b'}'|b',') {
        (original,at)
    } else {
        t.keyword("as")?;
        t.ident()?
    };
    if t.peek()? == b',' {t.punct(b',')?;}
    t.punct(b'}')?;
    t.keyword("from")?;
    let module=t.module()?;
    if t.peek()==Some(b';') {t.punct(b';')?;}
    t.space();
    (t.pos==text.len()).then_some(Binding{original,local,module,local_offset})
}

fn indexed_module(graph:&LocalGraph,from:&str,module:&str,target:&str)->bool {
    if from.is_empty() || from.contains(['\\',':']) || from.chars().any(char::is_control)
        || from.split('/').any(|p|matches!(p,""|"."|"..")) {return false;}
    let mut parts:Vec<_>=from.split('/').collect();
    parts.pop();
    for piece in module.split('/') {
        match piece {
            "" => return false,
            "." => {},
            ".." => {if parts.pop().is_none(){return false;}},
            _ => parts.push(piece),
        }
    }
    let Some(leaf)=parts.last() else{return false};
    // Exclude emitted JS extension remapping and alias/package lookup. The
    // normalized module edge must terminate at the exact owning source file.
    if leaf.contains('.') && !leaf.ends_with(".ts") && !leaf.ends_with(".tsx") {return false;}
    let base=parts.join("/");
    let mut found=BTreeSet::new();
    if graph.has_file(&base) {found.insert(base.clone());}
    for ext in ["ts","tsx","js","jsx","mts","cts","mjs","cjs","ets"] {
        for path in [format!("{base}.{ext}"),format!("{base}/index.{ext}")] {
            if graph.has_file(&path) {found.insert(path);}
        }
    }
    // This is a conservative census of indexed paths, not a claim about
    // ignored files, actual loader resolution or compiler completeness.
    found.len()==1 && found.contains(target)
}

#[derive(Clone, Copy)]
struct Import<'a> {
    node:&'a Node,
    binding:Binding<'a>,
}
pub(super) struct Source<'a> {
    evidence:Evidence<'a>,
    file:&'a Node,
    named:BTreeMap<&'a str,Vec<Import<'a>>>,
    import_counts:BTreeMap<&'a str,usize>,
    imports:BTreeMap<(&'a str,u32,u32),usize>,
    implements:BTreeMap<(&'a str,u32,u32),Vec<&'a str>>,
    import_edges:BTreeMap<(u32,u32),Vec<&'a LocalEdge>>,
}
impl<'a> Source<'a> {
    pub(super) fn new(graph:&'a LocalGraph,facts:&'a GraphFile)->Result<Option<Self>> {
        if !matches!(facts.language.as_str(),"typescript"|"tsx") || !compiler_free(facts) {
            return Ok(None);
        }
        let evidence=Evidence::new(graph,facts)?;
        let mut roots=facts.nodes.iter().filter(|n|n.kind=="file");
        let Some(file)=roots.next() else{return Ok(None)};
        if roots.next().is_some() || file.id!=format!("file:{}",facts.path)
            || evidence.node(&file.id).is_none() {return Ok(None);}
        let mut named=BTreeMap::<_,Vec<_>>::new();
        for n in facts.nodes.iter().filter(|n|n.kind=="import") {
            if let Some(binding)=n.signature.as_deref().and_then(parse_import) {
                named.entry(binding.local).or_default().push(Import{node:n,binding});
            }
        }
        let mut import_counts=BTreeMap::<_,usize>::new();
        let mut imports=BTreeMap::<_,usize>::new();
        let mut implements=BTreeMap::<_,Vec<_>>::new();
        for r in &facts.references {
            if r.reference_kind=="imports" && r.from_node_id==file.id {
                *import_counts.entry(r.reference_name.as_str()).or_default()+=1;
            }
            if r.source_file_path.as_deref().is_some_and(|p|p!=facts.path) {continue;}
            if r.reference_kind=="imports" && r.from_node_id==file.id {
                *imports.entry((r.reference_name.as_str(),r.line,r.column)).or_default()+=1;
            } else if r.reference_kind=="implements" {
                implements.entry((r.from_node_id.as_str(),r.line,r.column)).or_default().push(r.reference_name.as_str());
            }
        }
        let mut import_edges=BTreeMap::<_,Vec<_>>::new();
        for e in graph.outgoing(&file.id).filter(|e|e.kind=="imports") {
            if let Some(site)=e.line.zip(e.column) {
                import_edges.entry(site).or_default().push(e);
            }
        }
        Ok(Some(Self{evidence,file,named,import_counts,imports,implements,import_edges}))
    }

    fn import_edge(&self,line:u32,col:u32,target:&str,basis:&str)->bool {
        let Some([edge])=self.import_edges.get(&(line,col)).map(Vec::as_slice) else{return false};
        edge.target==target && edge.provenance=="heuristic"
            && self.evidence.stored_edge(edge).is_some_and(|e|e.metadata["basis"]==basis)
    }
    fn exact_binding(&self, alias:&str,owner:&Node,target_file:&Node)->bool {
        let Some([import])=self.named.get(alias).map(Vec::as_slice) else{return false};
        let n=import.node;
        let binding=import.binding;
        let Some(signature)=n.signature.as_deref() else{return false};
        if binding.original!=owner.name || binding.module!=n.name
            || self.evidence.node(&n.id).is_none()
            || self.evidence.parent(&n.id).is_none_or(|p|p.id!=self.file.id)
            || n.start_line!=n.end_line
            || n.start_column.checked_add(signature.len() as u32)!=Some(n.end_column)
            || self.import_counts.get(alias)!=Some(&1)
        {return false;}
        let Some(local_col)=n.start_column.checked_add(binding.local_offset) else{return false};
        self.imports.get(&(binding.module,n.start_line,n.start_column))==Some(&1)
            && self.imports.get(&(alias,n.start_line,local_col))==Some(&1)
            && self.import_edge(n.start_line,n.start_column,&target_file.id,"esm-file")
            && self.import_edge(n.start_line,local_col,&owner.id,"esm-export")
            && indexed_module(self.evidence.graph,&self.file.file_path,binding.module,&target_file.file_path)
    }
    pub(super) fn certified_class(&self,id:&str,links:&[&LocalEdge],owner:&Node,target_file:&Node)->Option<&'a Node> {
        let class=self.evidence.node(id)?;
        if class.kind!="class" || self.evidence.parent(id).is_none_or(|p|p.id!=self.file.id) {return None;}
        for edge in links {
            let (line,col)=edge.line.zip(edge.column)?;
            let [alias]=self.implements.get(&(id,line,col))?.as_slice() else{return None};
            if !self.evidence.raw_link_named(edge,class,alias,"esm-export")
                || !self.exact_binding(alias,owner,target_file) {return None;}
        }
        Some(class)
    }
    pub(super) fn member(&self,class:&Node,name:&str)->(&'static str,Option<&'a LocalNode>) {
        self.evidence.member(class,name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_single_named_import_token_offsets_and_refusals() {
        for (text,original,local,module) in [
            ("import { Port } from './nodes';","Port","Port","./nodes"),
            ("import { Port as Alias } from './nodes';","Port","Alias","./nodes"),
            ("import type { Port as TypeAlias, } from \"../nodes\";","Port","TypeAlias","../nodes"),
            ("import{Port}from'./nodes'","Port","Port","./nodes"),
        ] {
            let b=parse_import(text).unwrap();
            assert_eq!((b.original,b.local,b.module),(original,local,module));
            assert_eq!(&text[b.local_offset as usize..b.local_offset as usize+local.len()],local);
        }
        for text in [
            "import Default from './nodes';","import * as Api from './nodes';",
            "import { Port, Local } from './nodes';","import { type Port } from './nodes';",
            "import { Port } from '@alias/nodes';","import { Port } from 'pkg';",
            "import { Port } from './no\\u0064es';","import { Port } from './nodes'; extra",
            "import { /* x */ Port } from './nodes';","import {\nPort } from './nodes';",
        ] {assert!(parse_import(text).is_none(),"{text}");}
        assert!(parse_import(&format!("import {{ Port }} from './{}';","x".repeat(512))).is_none());
    }
}
