//! Static infrastructure references: resolving names never evaluates Nix,
//! executes Terraform, reads remote state or fetches a registry module.
mod remote;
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
        let mut positions = BTreeSet::new();
        for b in children(body).filter(|n| n.kind() == "block") {
            let Some(ty) = child(b, "identifier") else {
                continue;
            };
            if !matches!(&src[ty.byte_range()], "module" | "variable") {
                continue;
            }
            // The raw graph identifies this attribute scope by file and declaration
            // line. Never borrow another declaration's attributes on that line,
            // even if the first or second block is empty.
            let line = b.start_position().row as u32 + 1;
            if !positions.insert(line) {
                self.0.remove(&(path.into(), line));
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
                    if k == "component" {
                        attrs.remove("componentVar");
                    }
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
                self.0.insert((path.into(), line), attrs);
            }
        }
    }
}
#[derive(Default)]
pub struct Context<'a> {
    specs: BTreeMap<(&'a str, &'a str), Vec<&'a Node>>,
    tf_files: BTreeMap<&'a str, Vec<&'a Node>>,
    // A broad name census vetoes ambiguity, but cannot select a target on
    // spelling alone. The target must also live in the consumer's checkout layout.
    remote_outputs: BTreeMap<(&'a str, &'a str), Vec<&'a Node>>,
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
                            if n.kind == "variable" && n.qualified_name.starts_with("output.") {
                                let leaf = d.rsplit('/').next().unwrap_or(d);
                                ctx.remote_outputs
                                    .entry((leaf, &n.qualified_name))
                                    .or_default()
                                    .push(n);
                            }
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
    pub fn target(
        &self,
        f: &GraphFile,
        r: &Reference,
        attrs: &Attrs,
        covered: &BTreeSet<&str>,
    ) -> Option<String> {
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
            if node.kind != "module" || covered.contains(node.file_path.as_str()) {
                return None;
            }
            let attr = attrs.0.get(&(node.file_path.clone(), node.start_line))?;
            let source = attr.get("source")?;
            if let Some(out) = member.strip_prefix("remote-output.") {
                let comp = attr.get("component").or_else(|| {
                    let var = self.one(d, attr.get("componentVar")?)?;
                    if covered.contains(var.file_path.as_str()) {
                        return None;
                    }
                    attrs
                        .0
                        .get(&(var.file_path.clone(), var.start_line))?
                        .get("default")
                })?;
                let expected = remote::producer_directory(source, d, comp)?;
                let output = format!("output.{out}");
                let leaf = comp.rsplit('/').next()?;
                let group = self.remote_outputs.get(&(leaf, output.as_str()))?;
                if group.len() > 256 {
                    return None;
                }
                let suffix = format!("/{comp}");
                let mut candidates = group.iter().copied().filter(|n| {
                    let parent = dir(&n.file_path);
                    parent == comp || parent.ends_with(&suffix)
                });
                let first = candidates.next()?;
                return (candidates.next().is_none()
                    && dir(&first.file_path) == expected
                    && !covered.contains(first.file_path.as_str()))
                .then(|| first.id.clone());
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

#[cfg(test)]
mod tests {
    use super::*;
    const PRODUCER: &str = "mono/components/terraform/net/outputs.tf";
    const CONSUMER: &str = "mono/components/terraform/app/main.tf";
    const VAR: &str = "mono/components/terraform/app/vars.tf";
    const OFFICIAL: &str = "cloudposse/stack-config/yaml//modules/remote-state";
    fn f(path: &str, text: &str) -> GraphFile {
        cg_extract::extract(path, text, "terraform").unwrap()
    }
    #[test]
    fn only_a_unique_whole_plain_value_can_name_a_local_source_or_provider() {
        let local = |s: &str| {
            let code = format!("module \"v\" {{\n{s}\n}}");
            let file = f("m.tf", &code);
            file.references
                .iter()
                .any(|r| r.reference_name == "module.v:file")
        };
        assert!(local(
            "source = \"./child\" # literal, not a deployed module"
        ));
        assert!(local("source = \"../sibling\" // trailing trivia"));
        for val in [
            r#"source = flag ? "./bad" : "./other""#,
            r#"source = fn("./bad")"#,
            r#"source = "./${var.name}""#,
            r#"source = "./%{if true}child%{endif}""#,
            r#"source = "vendor/remote/work""#,
            "source = \"./a\"\nsource = \"./b\"",
        ] {
            assert!(!local(val), "{val}");
        }
        let provider = |attrs: &str| {
            let g = f("provider.tf", &format!("provider \"aws\" {{\n{attrs}\n}}"));
            g.nodes
                .into_iter()
                .filter(|n| n.kind == "namespace")
                .map(|n| n.qualified_name)
                .collect::<Vec<_>>()
        };
        assert_eq!(provider("region = \"use\""), ["provider.aws"]);
        assert_eq!(provider("alias = \"east-1\""), ["provider.aws.east-1"]);
        for v in [
            r#"alias = fn("east")"#,
            r#"alias = "e${var.n}""#,
            "alias = \"east\"\nalias = \"west\"",
            "alias = \"bad shade\"",
        ] {
            assert!(provider(v).is_empty(), "{v}");
        }
        let raw = cg_extract::extract_raw(
            "x.tf",
            "module \"v\" { source = flag ? \"./a\" : \"./b\" }",
            "terraform",
        )
        .unwrap();
        assert!(raw
            .references
            .iter()
            .any(|r| r.reference_name == "module.v:file"));
    }

    #[test]
    fn ambiguous_header_line_cannot_borrow_attrs_even_from_an_empty_peer() {
        for text in [
            "module \"a\" {} module \"b\" { source=\"./b\" }",
            "module \"b\" { source=\"./b\" } module \"a\" {}",
            "variable \"v\" {default=\"net\"} variable \"w\" {} variable \"x\" {default=\"alt\"}",
        ] {
            let g = f("a.tf", text);
            assert!(g.nodes.iter().filter(|n| n.kind != "file").count() >= 2);
            let mut attrs = Attrs::default();
            attrs.add("a.tf", text);
            assert!(attrs.0.is_empty(), "{text}");
        }
        let mut attrs = Attrs::default();
        attrs.add("a.tf", "module \"a\" {}\nmodule \"b\" {source=\"./b\"}");
        assert_eq!(attrs.0[&("a.tf".into(), 2)]["source"], "./b");
    }

    #[test]
    fn state_navigation_needs_adapter_source_component_layout_unique_output_and_authority() {
        let target = |adapter: &str,
                      component: &str,
                      producer: &str,
                      decoy: Option<&str>,
                      covered: &[&str]| {
            let src=format!("module \"n\" {{\n source = \"{adapter}\"\n component = {component}\n}}\noutput \"result\" {{ value = module.n.outputs.answer }}\n");
            let vars = "variable \"component_name\" { default = \"net\" }";
            let out = "output \"answer\" { value = 2 }";
            let mut files = vec![f(CONSUMER, &src), f(VAR, vars), f(producer, out)];
            if let Some(decoy) = decoy {
                files.push(f(decoy, out));
            }
            let refs = files[0]
                .references
                .iter()
                .find(|r| r.reference_name == "module.n:remote-output.answer")
                .unwrap();
            let mut attrs = Attrs::default();
            attrs.add(CONSUMER, &src);
            attrs.add(VAR, vars);
            Context::new(&files).target(&files[0], refs, &attrs, &covered.iter().copied().collect())
        };
        assert!(target(OFFICIAL, "\"net\"", PRODUCER, None, &[]).is_some());
        assert!(target(
            &format!("registry.terraform.io/{OFFICIAL}"),
            "var.component_name",
            PRODUCER,
            None,
            &[]
        )
        .is_some());
        for miss in [
            "./remote-state",
            "other/stack-config/yaml//modules/remote-state",
            "example.org/cloudposse/stack-config/yaml//modules/remote-state",
            "cloudposse/stack-config/yaml//modules/remote-state/extra",
        ] {
            assert!(target(miss, "\"net\"", PRODUCER, None, &[]).is_none());
        }
        for miss in [
            "\"..\"",
            "\"net/../net\"",
            "var.unknown",
            "var.component_name\ncomponent = var.unknown",
            "join(\"\",[\"net\"])",
        ] {
            assert!(target(OFFICIAL, miss, PRODUCER, None, &[]).is_none());
        }
        assert!(target(OFFICIAL, "\"net\"", "unrelated/net/output.tf", None, &[]).is_none());
        assert!(target(OFFICIAL, "\"net\"", PRODUCER, Some("decoy/net/x.tf"), &[]).is_none());
        for path in [PRODUCER, VAR, CONSUMER] {
            assert!(target(OFFICIAL, "var.component_name", PRODUCER, None, &[path]).is_none());
        }
    }
}
