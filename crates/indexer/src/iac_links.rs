//! Static infrastructure references: resolving names never evaluates Nix,
//! executes Terraform, reads remote state or fetches a registry module.
use cg_core::{GraphFile, Node, Reference};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::{Node as Ast, Parser};
fn children(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn child<'t>(n: Ast<'t>, k: &str) -> Option<Ast<'t>> {
    children(n).find(|n| n.kind() == k)
}
fn literal(s: &str) -> Option<&str> {
    let s = s.trim().strip_prefix('"')?.strip_suffix('"')?;
    (!s.contains(['"', '\\', '\0']) && !s.contains("${") && !s.contains("%{")).then_some(s)
}
fn dir(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |x| x.0)
}
fn rel(base: &str, path: &str) -> Option<String> {
    if !(path.starts_with("./") || path.starts_with("../"))
        || path.contains(['\\', '$', '<', '>', '\0', ':'])
    {
        return None;
    }
    super::resolution::norm(&Path::new(base).join(path))
}
/// Source attributes indexed by (file path, 1-based declaration line).
#[derive(Default)]
pub struct Attrs(pub BTreeMap<(String, u32), BTreeMap<String, String>>);
impl Attrs {
    pub fn add(&mut self, path: &str, src: &str) {
        if !src.contains("module") && !src.contains("variable") {
            return;
        }
        let mut p = Parser::new();
        let Some(tree) = cg_kernel::grammar_for("terraform")
            .and_then(|g| p.set_language(&g).ok())
            .and_then(|_| p.parse(src, None))
        else {
            return;
        };
        let root = tree.root_node();
        let Some(body) = child(root, "body") else {
            return;
        };
        for b in children(body).filter(|n| n.kind() == "block") {
            let Some(ty) = child(b, "identifier") else {
                continue;
            };
            if !matches!(&src[ty.byte_range()], "module" | "variable") {
                continue;
            }
            let Some(body) = child(b, "body") else {
                continue;
            };
            let mut attrs = BTreeMap::new();
            let mut seen = BTreeSet::new();
            for a in children(body).filter(|n| n.kind() == "attribute") {
                let (Some(key), Some(expr)) = (child(a, "identifier"), child(a, "expression"))
                else {
                    continue;
                };
                let k = &src[key.byte_range()];
                if !matches!(k, "source" | "component" | "default") {
                    continue;
                }
                // Invalid duplicate declarations never resolve via the earlier value.
                if !seen.insert(k) {
                    attrs.remove(k);
                    continue;
                }
                let raw = src[expr.byte_range()].trim();
                if let Some(value) = literal(raw) {
                    attrs.insert(k.into(), value.into());
                } else if k == "component"
                    && raw
                        .strip_prefix("var.")
                        .is_some_and(super::resolution::ident)
                {
                    attrs.insert("componentVar".into(), raw.into());
                }
            }
            if !attrs.is_empty() {
                self.0
                    .insert((path.into(), b.start_position().row as u32 + 1), attrs);
            }
        }
    }
}
#[derive(Default)]
pub struct Context<'a> {
    specs: BTreeMap<(&'a str, &'a str), Vec<&'a Node>>,
    tf_files: BTreeMap<&'a str, Vec<&'a Node>>,
    nix_files: BTreeMap<&'a str, &'a Node>,
}
impl<'a> Context<'a> {
    pub fn new(files: &'a [GraphFile]) -> Self {
        let mut ctx = Self::default();
        for f in files {
            match f.language.as_str() {
                "nix" => {
                    if let Some(n) = f.nodes.iter().find(|n| n.kind == "file") {
                        ctx.nix_files.insert(&f.path, n);
                    }
                }
                "terraform" => {
                    for n in &f.nodes {
                        let d = dir(&f.path);
                        if n.kind == "file" {
                            if f.path.ends_with(".tf") || f.path.ends_with(".tofu") {
                                ctx.tf_files.entry(d).or_default().push(n);
                            }
                        } else {
                            ctx.specs.entry((d, &n.qualified_name)).or_default().push(n);
                        }
                    }
                }
                _ => (),
            }
        }
        ctx
    }
    fn one(&self, d: &str, q: &str) -> Option<&'a Node> {
        let [n] = self.specs.get(&(d, q))?.as_slice() else {
            return None;
        };
        Some(n)
    }
    pub fn target(&self, f: &GraphFile, r: &Reference, attrs: &Attrs) -> Option<String> {
        let d = dir(&f.path);
        let q = &r.reference_name;
        if f.language == "nix" && r.reference_kind == "imports" {
            let p = rel(d, q)?;
            let target = self.nix_files.get(p.as_str()).or_else(|| {
                self.nix_files.get(
                    if p.is_empty() {
                        "default.nix".into()
                    } else {
                        format!("{p}/default.nix")
                    }
                    .as_str(),
                )
            })?;
            return Some(target.id.clone());
        }
        if f.language != "terraform" {
            return None;
        }
        if let Some((decl, member)) = q.split_once(':') {
            let node = self.one(d, decl)?;
            if node.kind != "module" {
                return None;
            }
            let attr = attrs.0.get(&(node.file_path.clone(), node.start_line))?;
            let source = attr.get("source")?;
            if let Some(out) = member.strip_prefix("remote-output.") {
                if !source.split('/').any(|p| p == "remote-state") {
                    return None;
                }
                let comp = attr.get("component").or_else(|| {
                    let var = self.one(d, attr.get("componentVar")?)?;
                    attrs
                        .0
                        .get(&(var.file_path.clone(), var.start_line))?
                        .get("default")
                })?;
                if comp.is_empty()
                    || comp
                        .split('/')
                        .any(|p| p.is_empty() || p == ".." || p == ".")
                {
                    return None;
                }
                let output = format!("output.{out}");
                let suffix = format!("/{comp}");
                let mut found = self
                    .specs
                    .iter()
                    .filter(|((d, q), _)| *q == output && (*d == comp || d.ends_with(&suffix)))
                    .flat_map(|(_, n)| n);
                let first = found.next()?;
                return found.next().is_none().then(|| first.id.clone());
            }
            let dest = rel(d, source)?;
            if member == "file" {
                let fs = self.tf_files.get(dest.as_str())?;
                let n = fs
                    .iter()
                    .copied()
                    .find(|n| n.name == "main.tf")
                    .or_else(|| fs.iter().copied().min_by_key(|n| &n.file_path))?;
                return Some(n.id.clone());
            }
            if member.starts_with("var.") || member.starts_with("output.") {
                return self.one(&dest, member).map(|n| n.id.clone());
            }
            return None;
        }
        if let Some(n) = self.specs.get(&(d, q)) {
            return (n.len() == 1).then(|| n[0].id.clone());
        }
        if (f.path.ends_with(".tfvars") && q.starts_with("var.")) || q.starts_with("provider.") {
            for parent in Path::new(d).ancestors().skip(1).filter_map(Path::to_str) {
                if let Some(n) = self.specs.get(&(parent, q)) {
                    return (n.len() == 1).then(|| n[0].id.clone());
                }
            }
        }
        None
    }
}
