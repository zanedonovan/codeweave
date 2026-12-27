//! Exact, source-free, repository-local declaration-family evidence.
//! Read only canonical indexed facts. Never open a checkout or infer dispatch.
use crate::{GraphFile, LocalEdge, LocalGraph, LocalNode, Node, ReadView};
use anyhow::{ensure, Context, Result};
use rusqlite::OptionalExtension;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
mod direct_named_esm;

const MAX_FILE_FACTS: usize = 4 * 1024 * 1024;
const MAX_ESM_FACT_FILES: usize = 32;
const MAX_ESM_FACT_BYTES: usize = 16 * 1024 * 1024;
const MAX_INCOMING: usize = 512;
const SAMPLES: usize = 8;
const PREFIX: &str = "ts-interface-method:";

impl ReadView<'_> {
    /// The repository-local read adapter used by CLI and the explicitly granted
    /// MCP transport. Operations needing private indexed metadata do not change
    /// the ordinary LocalGraph public projection.
    pub fn navigate_local(&self, repo: &str, operation: &str, args: &Value) -> Result<Value> {
        let graph=self.local_graph(repo)?;
        if operation != "interfaceFamily" {
            return graph.navigate(operation,args);
        }
        let obj=args.as_object().context("expected interfaceFamily arguments")?;
        ensure!(obj.contains_key("id") && obj.keys().all(|k| matches!(k.as_str(), "id" | "includeDirectNamedEsm")),
            "interfaceFamily requires an exact signature id and optional includeDirectNamedEsm");
        let include_esm = obj.get("includeDirectNamedEsm")
            .map(|v| v.as_bool().context("includeDirectNamedEsm must be boolean"))
            .transpose()?.unwrap_or(false);
        let id=obj["id"].as_str().context("expected interface signature id")?;
        let root=graph.node(id).context("indexed interface signature not found")?;
        ensure!(root.kind=="method" && id.strip_prefix(PREFIX).is_some_and(|s|s.len()==64
            && s.bytes().all(|b|b.is_ascii_digit() || (b'a'..=b'f').contains(&b))),
            "expected an exact TypeScript interface signature id");
        // No retained source column or external path is opened. Reuse the
        // existing held repository graph and its global preflight limits.
        let (facts, bytes) = read_facts(self, repo, &root.file_path, MAX_FILE_FACTS)?;
        ensure!(facts.language==root.language && matches!(facts.language.as_str(),"typescript"|"tsx"),"unqualified interface source facts");
        let result=family(self,&graph,&facts,bytes,id,include_esm)?;
        crate::local_graph::checked_graph_value(&json!({"repo":repo,"revision":graph.revision,
            "partial":graph.partial(),"result":result}))
    }
}

fn read_facts(view: &ReadView<'_>, repo: &str, path: &str, cap: usize) -> Result<(GraphFile,usize)> {
    let row: Option<Option<String>> = view.transaction.query_row(
        "SELECT CASE WHEN octet_length(data)<=?3 THEN data END FROM file WHERE repo=?1 AND path=?2",
        rusqlite::params![repo,path,cap.min(MAX_FILE_FACTS)], |r|r.get(0)).optional()?;
    let data = row.flatten().context("missing or oversized indexed interface file facts")?;
    let facts: GraphFile = serde_json::from_str(&data)?;
    ensure!(facts.source.is_none() && facts.path == path, "unqualified interface source facts");
    Ok((facts,data.len()))
}
fn compiler_free(facts: &GraphFile) -> bool {
    facts.nodes.iter().all(|n| n.scip_symbol.is_none() && n.metadata["scipDocumentHash"].is_null())
        && facts.references.iter().all(|r| r.scip_symbol.is_none())
}

fn signature_id(path:&str,owner:&str,name:&str,line:u32,column:u32)->String {
    let mut hash=Sha256::new();
    for value in [b"codeweave/ts-interface-method/v1".as_slice(),path.as_bytes(),owner.as_bytes(),name.as_bytes()] {
        hash.update((value.len() as u64).to_le_bytes());
        hash.update(value);
    }
    hash.update(line.to_le_bytes());hash.update(column.to_le_bytes());
    format!("{PREFIX}{:x}",hash.finalize())
}
fn agrees(n:&Node, local:&LocalNode)->bool {
    n.id==local.id && n.kind==local.kind && n.name==local.name && n.qualified_name==local.qualified_name
        && n.file_path==local.file_path && n.language==local.language && n.start_line==local.start_line
        && n.end_line==local.end_line && n.start_column==local.start_column && n.end_column==local.end_column
}
fn within(owner:&Node, child:&Node)->bool {
    owner.file_path==child.file_path && owner.language==child.language
        && (owner.start_line,owner.start_column)<(child.start_line,child.start_column)
        && (child.start_line,child.start_column)<(child.end_line,child.end_column)
        && (child.end_line,child.end_column)<=(owner.end_line,owner.end_column)
}

struct Evidence<'a> {
    graph:&'a LocalGraph,
    nodes:BTreeMap<&'a str,&'a Node>,
    edges:BTreeMap<(&'a str,&'a str,&'a str),Vec<&'a crate::Edge>>,
    refs:BTreeMap<(&'a str,&'a str,u32,u32),usize>,
}
impl<'a> Evidence<'a> {
    fn new(graph:&'a LocalGraph,facts:&'a GraphFile)->Result<Self> {
        let mut nodes=BTreeMap::new();
        let mut edges=BTreeMap::<_,Vec<_>>::new();
        let mut refs=BTreeMap::<_,usize>::new();
        for n in &facts.nodes {
            ensure!(nodes.insert(n.id.as_str(),n).is_none(),"ambiguous indexed node identity");
            ensure!(n.file_path==facts.path && n.language==facts.language,"invalid interface file owner");
        }
        for e in &facts.edges {
            edges.entry((e.source.as_str(),e.target.as_str(),e.kind.as_str())).or_default().push(e);
        }
        for r in &facts.references {
            if r.reference_kind=="implements" && r.scip_symbol.is_none()
                && r.source_file_path.as_deref().is_none_or(|p|p==facts.path) {
                *refs.entry((r.from_node_id.as_str(),r.reference_name.as_str(),r.line,r.column)).or_default()+=1;
            }
        }
        Ok(Self{graph,nodes,edges,refs})
    }
    fn node(&self,id:&str)->Option<&'a Node> {
        let n=*self.nodes.get(id)?;
        (agrees(n,self.graph.node(id)?) && n.scip_symbol.is_none()
            && n.id.len()<=4096 && n.file_path.len()<=4096 && n.name.len()<=512
            && n.qualified_name.len()<=1024 && n.language.len()<=64).then_some(n)
    }
    fn stored_edge(&self,edge:&LocalEdge)->Option<&'a crate::Edge> {
        let mut matching=self.edges.get(&(edge.source.as_str(),edge.target.as_str(),edge.kind.as_str()))?
            .iter().copied().filter(|e|e.provenance==edge.provenance && e.line==edge.line && e.column==edge.column);
        let first=matching.next()?;
        matching.next().is_none().then_some(first)
    }
    fn parent(&self,id:&str)->Option<&'a Node> {
        let mut parents=self.graph.incoming(id).filter(|e|e.kind=="contains");
        let e=parents.next()?;
        if parents.next().is_some() || e.provenance!="tree-sitter" || e.line.is_some() || e.column.is_some() {
            return None;
        }
        self.stored_edge(e)?;
        self.node(&e.source)
    }
    fn raw_link(&self,edge:&LocalEdge,class:&Node,owner:&Node)->bool {
        self.raw_link_named(edge,class,&owner.name,"same-file")
    }
    fn raw_link_named(&self,edge:&LocalEdge,class:&Node,name:&str,basis:&str)->bool {
        let Some(stored)=self.stored_edge(edge) else {return false};
        if edge.provenance!="heuristic" || stored.metadata["basis"]!=basis {
            return false;
        }
        let (Some(line),Some(column))=(edge.line,edge.column) else {return false};
        if (line,column)<=(class.start_line,class.start_column) || (line,column)>=(class.end_line,class.end_column) {
            return false;
        }
        self.refs.get(&(class.id.as_str(),name,line,column))==Some(&1)
    }
    fn member(&self,class:&Node,name:&str)->(&'static str,Option<&'a LocalNode>) {
        // Count every indexed direct name match, including non-method rows.
        // Never choose among overload/homonym records by order.
        let mut candidates=self.graph.outgoing(&class.id).filter(|e|e.kind=="contains")
            .filter_map(|e|self.graph.node(&e.target)).filter(|n|n.name==name);
        let Some(local)=candidates.next() else {return ("noIndexedDirectMember",None)};
        if candidates.next().is_some() {return ("ambiguousIndexedMember",None)}
        let Some(n)=self.node(&local.id) else {return ("unqualifiedIndexedMember",None)};
        if n.kind!="method" || n.is_ts_interface_signature() || n.metadata["isStatic"]!=false
            || matches!(n.metadata["visibility"].as_str(),Some("private"|"protected"))
            || !within(class,n) || n.qualified_name!=format!("{}::{name}",class.qualified_name)
            || self.parent(&n.id).is_none_or(|p|p.id!=class.id)
        {return ("unqualifiedIndexedMember",None)}
        ("uniqueIndexedDirectMethod",Some(local))
    }
}
fn family(view:&ReadView<'_>,graph:&LocalGraph,facts:&GraphFile,root_bytes:usize,id:&str,include_esm:bool)->Result<Value> {
    let ev=Evidence::new(graph,facts)?;
    let method=ev.node(id).context("unqualified indexed interface signature identity")?;
    ensure!(method.is_ts_interface_signature() && method.metadata["declarationOnly"]==true
        && method.metadata["runtimeVerified"]==false,"not an indexed declaration-only interface signature");
    let owner=ev.parent(id).context("ambiguous interface signature ownership")?;
    ensure!(owner.kind=="interface" && owner.metadata["isExported"]==true && within(owner,method)
        && method.qualified_name==format!("{}::{}",owner.qualified_name,method.name)
        && signature_id(&facts.path,&owner.id,&method.name,method.start_line,method.start_column)==method.id,
        "unqualified direct interface method declaration");
    let file=ev.parent(&owner.id).context("unqualified top-level interface owner")?;
    ensure!(file.kind=="file" && file.file_path==facts.path
        && compiler_free(facts),
        "compiler-owned or unqualified interface source");
    let mut incoming=BTreeMap::<&str,Vec<&LocalEdge>>::new();
    for e in graph.incoming(&owner.id).filter(|e|e.kind=="implements").take(MAX_INCOMING+1) {
        incoming.entry(e.source.as_str()).or_default().push(e);
    }
    ensure!(incoming.values().map(Vec::len).sum::<usize>()<=MAX_INCOMING,
        "interface family exceeds direct evidence budget; narrow scope");
    // Load only exact indexed files reached by an incoming class relation in
    // this opt-in profile. The default does not read additional file facts.
    let mut cross_facts = BTreeMap::new();
    if include_esm {
        let paths: BTreeSet<_> = incoming.iter().filter_map(|(id,links)| {
            let node=graph.node(id)?;
            (node.file_path!=facts.path && node.kind=="class"
                && matches!(node.language.as_str(),"typescript"|"tsx")
                && links.iter().all(|e|e.provenance=="heuristic"))
                .then_some(node.file_path.as_str())
        }).collect();
        ensure!(paths.len()+1<=MAX_ESM_FACT_FILES,"direct ESM interface family exceeds file evidence budget");
        let mut bytes=root_bytes;
        for path in paths {
            let (source,size)=read_facts(view,&graph.repo,path,MAX_ESM_FACT_BYTES.saturating_sub(bytes))?;
            bytes+=size;
            ensure!(bytes<=MAX_ESM_FACT_BYTES,"direct ESM interface family exceeds aggregate evidence budget");
            cross_facts.insert(path,source);
        }
    }
    let mut cross_sources=BTreeMap::new();
    for (path,source) in &cross_facts {
        if let Some(authority)=direct_named_esm::Source::new(graph,source)? {
            cross_sources.insert(*path,authority);
        }
    }
    let mut admitted=Vec::new();
    let mut cross=0;
    let mut cross_admitted=0;
    let mut other=0;
    for (id,links) in incoming {
        let Some(local)=graph.node(id) else {other+=1;continue};
        if local.file_path!=facts.path {
            if let Some(source)=cross_sources.get(local.file_path.as_str()) {
                if let Some(class)=source.certified_class(id,&links,owner,file) {
                    let sites: BTreeSet<_>=links.iter().filter_map(|e|e.line.zip(e.column)).collect();
                    let (status,member)=source.member(class,&method.name);
                    admitted.push((local,status,member,sites,"esm-export"));
                    cross_admitted+=1;
                    continue;
                }
            }
            cross+=1;
            continue;
        }
        let Some(class)=ev.node(id) else {other+=1;continue};
        if class.kind!="class" || class.language!=owner.language
            || ev.parent(id).is_none_or(|p|p.id!=file.id)
            || !links.iter().all(|e|ev.raw_link(e,class,owner))
        {other+=1;continue;}
        let mut sites:BTreeSet<_>=BTreeSet::new();
        for e in links {sites.insert((e.line.unwrap(),e.column.unwrap()));}
        let (status,member)=ev.member(class,&method.name);
        admitted.push((local,status,member,sites,"same-file"));
    }
    admitted.sort_by(|(a,_,_,_,_),(b,_,_,_,_)|(&a.file_path,a.start_line,a.start_column,&a.id).cmp(&(&b.file_path,b.start_line,b.start_column,&b.id)));
    let matched=admitted.iter().filter(|(_,_,m,_,_)|m.is_some()).count();
    let ambiguous=admitted.iter().filter(|(_,status,_,_,_)|*status=="ambiguousIndexedMember").count();
    let rows: Vec<_>=admitted.iter().take(SAMPLES).map(|(class,status,member,sites,basis)|json!({
        "class":class,"member":member,"memberDisposition":status,
        "implementsSites":sites.iter().map(|(line,column)|json!({"line":line,"column":column})).collect::<Vec<_>>(),
        "basis":basis,"runtimeVerified":false
    })).collect();
    let mut result=json!({
        "interface":graph.node(&owner.id),"signature":graph.node(id),"signatureDeclarationOnly":true,
        "scope":"same-file direct indexed TypeScript implements declarations only",
        "declaredClassCount":admitted.len(),"uniqueIndexedDirectMethodCount":matched,
        "ambiguousIndexedMemberCount":ambiguous,"otherMemberCount":admitted.len()-matched-ambiguous,
        "omittedCrossFileSources":cross,"omittedUnqualifiedSources":other,
        "sampleLimit":SAMPLES,"samplesTruncated":admitted.len()>SAMPLES,"samples":rows,
        "runtimeVerified":false,
        "meaning":"Recorded declaration relations and direct same-name indexed members only. No runtime target, call edge, overload/signature compatibility, inherited member or complete interface implementation claim."
    });
    if include_esm {
        result["scope"]=json!("same-file and qualified direct relative named ESM indexed TypeScript implements declarations only");
        result["crossFileAuthority"]=json!("directNamedEsmIndexedEvidence");
        result["admittedCrossFileSources"]=json!(cross_admitted);
        result["sameFileDeclaredClassCount"]=json!(admitted.len()-cross_admitted);
    }
    Ok(result)
}

mod explore;
