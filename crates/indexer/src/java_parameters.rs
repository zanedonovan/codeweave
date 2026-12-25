//! Bounded Java calls through a directly imported, statically typed parameter.
//! Existing field-backed Lombok projections are navigation evidence, not
//! proof of annotation processing or concrete virtual dispatch.
use cg_core::{Edge, GraphFile, Node};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node as Ast, Parser};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ty {
    Void,
    Bool,
    String,
}
impl Ty {
    fn parse(n: Ast<'_>, src: &str) -> Option<Self> {
        match (n.kind(), text(n, src)) {
            ("void_type", "void") => Some(Self::Void),
            ("boolean_type", "boolean") => Some(Self::Bool),
            ("type_identifier", "String") => Some(Self::String),
            _ => None,
        }
    }
    fn spelling(self) -> &'static str {
        match self {
            Self::Void => "void",
            Self::Bool => "boolean",
            Self::String => "String",
        }
    }
}
#[derive(Clone)]
struct Member {
    id: String,
    arg: Option<Ty>,
    ret: Ty,
    projected: bool,
}
struct Provider {
    file: String,
    class: String,
    members: BTreeMap<String, Vec<Member>>,
}
struct Site {
    file: String,
    owner: String,
    origin: String,
    target: String,
    local_key: String,
    name: String,
    arg: Option<Ty>,
    ret: Option<Ty>,
    line: u32,
    column: u32,
}
#[derive(Default)]
pub(super) struct Bridge {
    providers: BTreeMap<String, Vec<Provider>>,
    sites: Vec<Site>,
}
fn kids(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn only(n: Ast<'_>) -> Option<Ast<'_>> {
    let mut it = kids(n);
    let one = it.next()?;
    it.next().is_none().then_some(one)
}
fn text<'s>(n: Ast<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn field<'s>(n: Ast<'_>, name: &str, src: &'s str) -> Option<&'s str> {
    Some(text(n.child_by_field_name(name)?, src))
}
fn point(n: Ast<'_>, src: &str) -> (u32, u32) {
    let p = n.start_position();
    (
        p.row as u32 + 1,
        src[n.start_byte() - p.column..n.start_byte()]
            .encode_utf16()
            .count() as u32,
    )
}
fn ident(s: &str) -> bool {
    crate::resolution::ident(s)
}
fn package(root: Ast<'_>, src: &str) -> Option<String> {
    let mut declarations = kids(root).filter(|n| n.kind() == "package_declaration");
    let part = only(declarations.next()?)?;
    let name = text(part, src);
    (declarations.next().is_none() && name.split('.').all(ident)).then(|| name.into())
}
fn imports(root: Ast<'_>, src: &str) -> Option<BTreeMap<String, String>> {
    let mut result = BTreeMap::new();
    for n in kids(root).filter(|n| n.kind() == "import_declaration") {
        let q = only(n)?;
        if q.kind() != "scoped_identifier" || text(n, src).contains('*') {
            return None;
        }
        let name = text(q, src);
        // Reject static/wildcard imports, trivia inside the spelling, and
        // repeated bindings even when the repeated target is identical.
        let raw = text(n, src)
            .strip_prefix("import")?
            .trim()
            .strip_suffix(';')?
            .trim();
        if raw != name || !name.split('.').all(ident) {
            return None;
        }
        let (pkg, short) = name.rsplit_once('.')?;
        if result
            .insert(short.into(), format!("{pkg}::{short}"))
            .is_some()
        {
            return None;
        }
    }
    Some(result)
}
fn modifier<'s>(n: Ast<'_>, src: &'s str) -> Option<&'s str> {
    kids(n)
        .find(|n| n.kind() == "modifiers")
        .map(|m| text(m, src))
}
fn anchor<'a>(f: &'a GraphFile, n: Ast<'_>, src: &str, key: &str, kind: &str) -> Option<&'a Node> {
    let (line, column) = point(n, src);
    let mut candidates = f.nodes.iter().filter(|v| {
        v.kind == kind
            && v.qualified_name == key
            && v.start_line == line
            && v.start_column == column
            && v.end_line == n.end_position().row as u32 + 1
            && v.scip_symbol.is_none()
    });
    let target = candidates.next()?;
    (candidates.next().is_none() && f.nodes.iter().filter(|v| v.id == target.id).count() == 1)
        .then_some(target)
}
fn owned(f: &GraphFile, class: &str, member: &str) -> bool {
    f.edges
        .iter()
        .filter(|e| e.kind == "contains" && e.target == member)
        .count()
        == 1
        && f.edges
            .iter()
            .any(|e| e.kind == "contains" && e.source == class && e.target == member)
}
fn ordinary_member(f: &GraphFile, class: &Node, n: Ast<'_>, src: &str) -> Option<Member> {
    if modifier(n, src) != Some("public")
        || n.child_by_field_name("body").is_none()
        || n.child_by_field_name("type_parameters").is_some()
        || n.child_by_field_name("dimensions").is_some()
        || kids(n).any(|c| c.kind() == "throws")
    {
        return None;
    }
    let ret = Ty::parse(n.child_by_field_name("type")?, src)?;
    let mut params = kids(n.child_by_field_name("parameters")?);
    let arg = if let Some(p) = params.next() {
        if params.next().is_some()
            || p.kind() != "formal_parameter"
            || kids(p).count() != 2
            || modifier(p, src).is_some()
        {
            return None;
        }
        Some(Ty::parse(p.child_by_field_name("type")?, src)?)
    } else {
        None
    };
    let name = field(n, "name", src)?;
    let key = format!("{}::{name}", class.qualified_name);
    let v = anchor(f, n, src, &key, "method")?;
    if v.metadata["visibility"] != "public"
        || v.metadata["isStatic"] != false
        || v.metadata["model"].is_string()
        || !owned(f, &class.id, &v.id)
    {
        return None;
    }
    Some(Member {
        id: v.id.clone(),
        arg,
        ret,
        projected: false,
    })
}
fn projected_field(
    f: &GraphFile,
    class: &Node,
    n: Ast<'_>,
    src: &str,
) -> Option<Vec<(String, Member)>> {
    if modifier(n, src) != Some("private") || kids(n).count() != 3 {
        return None;
    }
    let ty = Ty::parse(n.child_by_field_name("type")?, src)?;
    if ty == Ty::Void {
        return None;
    }
    let decl = n.child_by_field_name("declarator")?;
    if decl.kind() != "variable_declarator" || kids(decl).count() != 1 {
        return None;
    }
    let name = field(decl, "name", src)?;
    if !ident(name)
        || !name.as_bytes().first()?.is_ascii_lowercase()
        || (ty == Ty::Bool && name.starts_with("is"))
    {
        return None;
    }
    let cap = format!("{}{}", name[..1].to_ascii_uppercase(), &name[1..]);
    let getter = format!("{}{}", if ty == Ty::Bool { "is" } else { "get" }, cap);
    let setter = format!("set{cap}");
    let (line, column) = point(decl, src);
    let mut members = Vec::new();
    for (m, arg, ret, sig) in [
        (
            getter.clone(),
            None,
            ty,
            format!("{} {getter}()", ty.spelling()),
        ),
        (
            setter.clone(),
            Some(ty),
            Ty::Void,
            format!("void {setter}({} {name})", ty.spelling()),
        ),
    ] {
        let key = format!("{}::{m}", class.qualified_name);
        let mut candidates = f
            .nodes
            .iter()
            .filter(|v| v.kind == "method" && v.qualified_name == key);
        let Some(v) = candidates.next() else { continue };
        if candidates.next().is_some()
            || v.start_line != line
            || v.start_column != column
            || v.metadata["model"] != "lombok-source-projection"
            || v.metadata["processorVerified"] != false
            || v.metadata["visibility"] != "public"
            || v.metadata["isStatic"] == true
            || v.scip_symbol.is_some()
            || v.signature.as_deref() != Some(sig.as_str())
            || !owned(f, &class.id, &v.id)
        {
            continue;
        }
        members.push((
            m,
            Member {
                id: v.id.clone(),
                arg,
                ret,
                projected: true,
            },
        ));
    }
    Some(members)
}
fn provider(
    f: &GraphFile,
    class: Ast<'_>,
    src: &str,
    key: &str,
    bindings: &BTreeMap<String, String>,
) -> Option<Provider> {
    let mods = modifier(class, src)?;
    // The existing extractor, not this bridge, certifies annotation identity.
    let modeled = mods.split_whitespace().collect::<Vec<_>>() == ["@Data", "public"]
        && bindings.get("Data").is_some_and(|s| s == "lombok::Data");
    if mods != "public" && mods != "public final" && !modeled {
        return None;
    }
    let class_node = anchor(f, class, src, key, "class")?;
    let body = class.child_by_field_name("body")?;
    let mut members = BTreeMap::<String, Vec<Member>>::new();
    let mut declared = BTreeMap::<String, usize>::new();
    for n in kids(body) {
        match n.kind() {
            "method_declaration" => {
                let name = field(n, "name", src)?.to_owned();
                *declared.entry(name.clone()).or_default() += 1;
                if let Some(m) = ordinary_member(f, class_node, n, src) {
                    members.entry(name).or_default().push(m);
                }
            }
            "field_declaration" => {
                if modeled {
                    for (name, m) in projected_field(f, class_node, n, src).unwrap_or_default() {
                        members.entry(name).or_default().push(m);
                    }
                }
            }
            // No nested types, inherited/initializer or unmodeled scope.
            _ => return None,
        }
    }
    members.retain(|name, ms| {
        let count = declared.get(name).copied().unwrap_or(0);
        ms.len() == 1 && count == if ms[0].projected { 0 } else { 1 }
    });
    Some(Provider {
        file: f.path.clone(),
        class: class_node.id.clone(),
        members,
    })
}
fn sites(
    f: &GraphFile,
    class: Ast<'_>,
    src: &str,
    pkg: &str,
    key: &str,
    bindings: &BTreeMap<String, String>,
) -> Vec<Site> {
    if modifier(class, src) != Some("public") {
        return Vec::new();
    }
    let Some(body) = class.child_by_field_name("body") else {
        return Vec::new();
    };
    if kids(body).any(|n| !matches!(n.kind(), "field_declaration" | "method_declaration")) {
        return Vec::new();
    }
    let Some(class_node) = anchor(f, class, src, key, "class") else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for method in kids(body).filter(|n| n.kind() == "method_declaration") {
        let Some(collect) = method_sites(f, method, src, pkg, key, bindings) else {
            continue;
        };
        if collect
            .iter()
            .all(|site| owned(f, &class_node.id, &site.owner))
        {
            result.extend(collect);
        }
    }
    result
}
fn method_sites(
    f: &GraphFile,
    method: Ast<'_>,
    src: &str,
    pkg: &str,
    key: &str,
    bindings: &BTreeMap<String, String>,
) -> Option<Vec<Site>> {
    if modifier(method, src) != Some("public")
        || method.child_by_field_name("type_parameters").is_some()
        || method.child_by_field_name("dimensions").is_some()
    {
        return None;
    }
    let param = only(method.child_by_field_name("parameters")?)?;
    if param.kind() != "formal_parameter" || kids(param).count() != 2 {
        return None;
    }
    let ty = param.child_by_field_name("type")?;
    if ty.kind() != "type_identifier" {
        return None;
    }
    let type_name = text(ty, src);
    let target = bindings.get(type_name)?;
    let import_name = target.replace("::", ".");
    if f.references
        .iter()
        .filter(|r| {
            r.reference_kind == "imports"
                && r.reference_name == import_name
                && r.scip_symbol.is_none()
        })
        .count()
        != 1
    {
        return None;
    }
    let receiver = field(param, "name", src)?;
    let name = field(method, "name", src)?;
    let owner = anchor(f, method, src, &format!("{key}::{name}"), "method")?;
    let ret = Ty::parse(method.child_by_field_name("type")?, src)?;
    let body = method.child_by_field_name("body")?;
    let stmts: Vec<_> = kids(body).collect();
    if stmts.is_empty()
        || stmts.len() > 32
        || (ret != Ty::Void && stmts.last()?.kind() != "return_statement")
    {
        return None;
    }
    let mut result = Vec::new();
    for (i, stmt) in stmts.iter().enumerate() {
        let returned = match stmt.kind() {
            "expression_statement" => None,
            "return_statement" if i + 1 == stmts.len() && ret != Ty::Void => Some(ret),
            _ => return None,
        };
        let call = only(*stmt)?;
        if call.kind() != "method_invocation"
            || call.child_by_field_name("type_arguments").is_some()
            || call.child_by_field_name("object")?.kind() != "identifier"
            || field(call, "object", src)? != receiver
        {
            return None;
        }
        let member = field(call, "name", src)?;
        let mut args = kids(call.child_by_field_name("arguments")?);
        let arg = if let Some(a) = args.next() {
            if args.next().is_some() || !matches!(text(a, src), "true" | "false") {
                return None;
            }
            Some(Ty::Bool)
        } else {
            None
        };
        let (line, column) = point(call, src);
        let reference_name = format!("{receiver}.{member}");
        let mut refs = f.references.iter().filter(|r| {
            r.from_node_id == owner.id
                && r.reference_kind == "calls"
                && r.reference_name == reference_name
                && r.line == line
                && r.column == column
                && r.scip_symbol.is_none()
        });
        refs.next()?;
        if refs.next().is_some() {
            return None;
        }
        result.push(Site {
            file: f.path.clone(),
            owner: owner.id.clone(),
            origin: key.into(),
            target: target.clone(),
            local_key: format!("{pkg}::{type_name}"),
            name: member.into(),
            arg,
            ret: returned,
            line,
            column,
        });
    }
    Some(result)
}
impl Bridge {
    pub fn scan(&mut self, f: &GraphFile, src: &str) {
        let mut parser = Parser::new();
        let Some(lang) = cg_kernel::grammar_for("java") else {
            return;
        };
        if parser.set_language(&lang).is_err() {
            return;
        }
        let Some(tree) = parser.parse(src, None) else {
            return;
        };
        let root = tree.root_node();
        if root.has_error() {
            return;
        }
        let Some(pkg) = package(root, src) else {
            return;
        };
        let Some(bindings) = imports(root, src) else {
            return;
        };
        let mut classes = kids(root).filter(|n| n.kind() == "class_declaration");
        let Some(class) = classes.next() else { return };
        if classes.next().is_some()
            || kids(root).any(|n| {
                !matches!(
                    n.kind(),
                    "class_declaration" | "import_declaration" | "package_declaration"
                )
            })
            || kids(class).any(|n| !matches!(n.kind(), "modifiers" | "identifier" | "class_body"))
        {
            return;
        }
        let Some(name) = field(class, "name", src) else {
            return;
        };
        let key = format!("{pkg}::{name}");
        // No local or explicit String shadowing. A whole-index package census
        // also checks same-package declarations before publishing.
        if name == "String" || bindings.contains_key("String") {
            return;
        }
        if let Some(p) = provider(f, class, src, &key, &bindings) {
            self.providers.entry(key.clone()).or_default().push(p);
        }
        self.sites
            .extend(sites(f, class, src, &pkg, &key, &bindings));
    }
    pub fn finish(
        self,
        files: &[GraphFile],
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        let mut census = BTreeMap::<&str, Vec<(&str, &Node)>>::new();
        let mut by_path = BTreeMap::<&str, &GraphFile>::new();
        for f in files.iter().filter(|f| f.language == "java") {
            by_path.insert(&f.path, f);
            for n in &f.nodes {
                if matches!(
                    n.kind.as_str(),
                    "class"
                        | "interface"
                        | "enum"
                        | "struct"
                        | "type_alias"
                        | "annotation"
                        | "record"
                ) {
                    census
                        .entry(&n.qualified_name)
                        .or_default()
                        .push((&f.path, n));
                }
            }
        }
        for site in self.sites {
            let Some([p]) = self.providers.get(&site.target).map(Vec::as_slice) else {
                continue;
            };
            let Some([(path, class)]) = census.get(site.target.as_str()).map(Vec::as_slice) else {
                continue;
            };
            let Some([(origin_path, origin)]) = census.get(site.origin.as_str()).map(Vec::as_slice)
            else {
                continue;
            };
            let Some(source_file) = by_path.get(site.file.as_str()) else {
                continue;
            };
            if *origin_path != site.file
                || origin.scip_symbol.is_some()
                || !owned(source_file, &origin.id, &site.owner)
                || *path != p.file
                || class.id != p.class
                || class.scip_symbol.is_some()
                || covered.contains(site.file.as_str())
                || covered.contains(p.file.as_str())
                || p.file == site.file
                || site.local_key != site.target && census.contains_key(site.local_key.as_str())
            {
                continue;
            }
            let Some([member]) = p.members.get(&site.name).map(Vec::as_slice) else {
                continue;
            };
            if member.arg != site.arg || site.ret.is_some_and(|ret| ret != member.ret) {
                continue;
            }
            let string_shadowed = [&site.local_key, &site.target].iter().any(|q| {
                q.rsplit_once("::")
                    .is_some_and(|(pkg, _)| census.contains_key(format!("{pkg}::String").as_str()))
            });
            if (member.ret == Ty::String || member.arg == Some(Ty::String))
                && (string_shadowed || census.contains_key("java.lang::String"))
            {
                continue;
            }
            let Some(target_file) = by_path.get(p.file.as_str()) else {
                continue;
            };
            // Revalidate after the Lombok configuration/provider veto and SCIP
            // overlays; never resurrect a discarded synthetic node.
            let mut matching = target_file.nodes.iter().filter(|n| n.id == member.id);
            let Some(target) = matching.next() else {
                continue;
            };
            if matching.next().is_some()
                || target.scip_symbol.is_some()
                || !owned(target_file, &p.class, &member.id)
                || member.projected
                    && (target.metadata["model"] != "lombok-source-projection"
                        || target.metadata["processorVerified"] != false)
            {
                continue;
            }
            let mut metadata = serde_json::json!({"basis":"java-imported-parameter-member","dispatch":"possible-virtual","runtimeVerified":false});
            if member.projected {
                metadata["processorVerified"] = false.into();
            }
            out.entry(site.file).or_default().push(Edge {
                source: site.owner,
                target: member.id.clone(),
                kind: "calls".into(),
                line: Some(site.line),
                column: Some(site.column),
                provenance: "heuristic".into(),
                metadata,
            });
        }
        out
    }
}
