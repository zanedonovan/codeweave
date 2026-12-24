//! Conventional, same-checkout Kotlin source-set declaration evidence.
//! Source directories do not attest a Gradle target or executed implementation.
mod aliases;
use super::{child, ident, kids, point, txt, Ast};
use cg_core::{Edge, GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};

type Scope = (String, String); // module root, source set
type Key = (Scope, String); // exact qualified name
fn scope(path: &str) -> Option<Scope> {
    let parts: Vec<_> = path.split('/').collect();
    let mut at = parts.iter().enumerate().filter(|(_, p)| **p == "src");
    let (i, _) = at.next()?;
    if at.next().is_some() || i + 2 >= parts.len() {
        return None;
    }
    let set = *parts.get(i + 1)?;
    matches!(set, "commonMain" | "jvmMain" | "androidMain")
        .then(|| (parts[..i].join("/"), set.into()))
}
#[derive(Clone, PartialEq, Eq)]
struct Signature {
    params: Vec<(String, String)>,
    result: String,
}
#[derive(Clone, PartialEq, Eq)]
enum Shape {
    Function(Signature),
    Class(BTreeMap<String, Signature>),
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Expect,
    Actual,
}
fn role(n: Ast, src: &str) -> Option<Role> {
    let m = child(n, "modifiers")?;
    if kids(m).count() != 1 {
        return None;
    }
    match txt(m, src) {
        "expect" => Some(Role::Expect),
        "actual" => Some(Role::Actual),
        _ => None,
    }
}
const PRIMITIVES: [&str; 5] = ["String", "Int", "Long", "Boolean", "Unit"];
fn primitive_import_conflict(root: Ast, src: &str) -> bool {
    child(root, "import_list").is_some_and(|list| {
        kids(list).any(|n| {
            if n.kind() != "import_header" || txt(n, src).contains('*') {
                return true;
            }
            let Some(id) = child(n, "identifier") else {
                return true;
            };
            let full = txt(id, src);
            let local = child(n, "import_alias")
                .and_then(|a| kids(a).next())
                .map(|a| txt(a, src))
                .or_else(|| full.rsplit('.').next());
            local.is_none_or(|name| PRIMITIVES.contains(&name))
        })
    })
}
fn simple_type(n: Ast, src: &str) -> Option<String> {
    let nullable = n.kind() == "nullable_type";
    let t = if nullable { child(n, "user_type")? } else { n };
    if t.kind() != "user_type" || kids(t).count() != 1 {
        return None;
    }
    let id = child(t, "type_identifier")?;
    let name = txt(id, src);
    if t.byte_range() != id.byte_range()
        || !matches!(name, "String" | "Int" | "Long" | "Boolean" | "Unit")
    {
        return None;
    }
    if nullable && txt(n, src) != format!("{name}?") {
        return None;
    }
    Some(if nullable {
        format!("{name}?")
    } else {
        name.into()
    })
}
fn signature(n: Ast, src: &str, expected: Option<Role>, body: bool) -> Option<Signature> {
    let mut cs = kids(n);
    let name = if let Some(role_expected) = expected {
        if role(n, src) != Some(role_expected) || cs.next()?.kind() != "modifiers" {
            return None;
        }
        cs.next()?
    } else {
        let first = cs.next()?;
        // Only ordinary provider methods use role=None with a body.
        if body
            && first.kind() == "modifiers"
            && txt(first, src) == "public"
            && kids(first).count() == 1
        {
            cs.next()?
        } else {
            first
        }
    };
    if name.kind() != "simple_identifier" || !ident(txt(name, src)) {
        return None;
    }
    let ps = cs.next()?;
    if ps.kind() != "function_value_parameters" {
        return None;
    }
    let mut params = Vec::new();
    for p in kids(ps) {
        if p.kind() != "parameter" {
            return None;
        }
        let v: Vec<_> = kids(p).collect();
        let [id, ty] = v.as_slice() else {
            return None;
        };
        if id.kind() != "simple_identifier" || !ident(txt(*id, src)) {
            return None;
        }
        params.push((txt(*id, src).into(), simple_type(*ty, src)?));
    }
    let next = cs.next();
    let result = if next.is_some_and(|x| matches!(x.kind(), "user_type" | "nullable_type")) {
        let t = simple_type(next?, src)?;
        if body && cs.next()?.kind() != "function_body" {
            return None;
        }
        t
    } else {
        // Only explicit return types or Unit block/expect declarations.
        if body {
            let b = next?;
            if b.kind() != "function_body" || b.child(0)?.kind() != "{" {
                return None;
            }
        } else if next.is_some() {
            return None;
        }
        "Unit".into()
    };
    if cs.next().is_some() {
        return None;
    }
    Some(Signature { params, result })
}
fn shape(n: Ast, src: &str, r: Role) -> Option<Shape> {
    if n.kind() == "function_declaration" {
        return signature(n, src, Some(r), r == Role::Actual).map(Shape::Function);
    }
    if n.kind() != "class_declaration" || !n.children(&mut n.walk()).any(|x| x.kind() == "class") {
        return None;
    }
    let mut cs = kids(n);
    if cs.next()?.kind() != "modifiers" || cs.next()?.kind() != "type_identifier" {
        return None;
    }
    let mut methods = BTreeMap::new();
    if let Some(b) = cs.next() {
        if b.kind() != "class_body" {
            return None;
        }
        for m in kids(b) {
            if m.kind() != "function_declaration" {
                return None;
            }
            let name = txt(child(m, "simple_identifier")?, src);
            let mode = if r == Role::Actual {
                Some(Role::Actual)
            } else {
                None
            };
            if methods
                .insert(name.into(), signature(m, src, mode, r == Role::Actual)?)
                .is_some()
            {
                return None;
            }
        }
    }
    (cs.next().is_none()).then_some(Shape::Class(methods))
}
fn package(root: Ast, src: &str) -> Option<String> {
    let p = child(child(root, "package_header")?, "identifier")?;
    let s = txt(p, src);
    s.split('.').all(ident).then(|| s.into())
}
#[derive(Clone)]
struct Def {
    id: String,
    path: String,
    role: Role,
    shape: Shape,
    line: u32,
    col: u32,
}
struct Use {
    scope: Scope,
    path: String,
    key: String,
    raw: Reference,
    args: Option<Vec<String>>, // None is an authenticated import
}
#[derive(Default)]
pub(super) struct Kmp {
    aliases: aliases::Bridge,
    census: BTreeMap<Key, Vec<String>>,
    defs: BTreeMap<Key, Def>,
    uses: Vec<Use>,
    opaque: BTreeSet<Scope>,
    primitive_conflicts: BTreeSet<(String, String)>,
}
fn direct_top_level_call(n: Ast, root: Ast) -> bool {
    let Some(stmt) = n.parent() else {
        return false;
    };
    if !matches!(
        stmt.kind(),
        "property_declaration" | "jump_expression" | "statements"
    ) {
        return false;
    }
    let block = if stmt.kind() == "statements" {
        Some(stmt)
    } else {
        stmt.parent().filter(|n| n.kind() == "statements")
    };
    block
        .and_then(|b| b.parent())
        .filter(|b| b.kind() == "function_body")
        .and_then(|b| b.parent())
        .filter(|f| f.kind() == "function_declaration")
        .and_then(|f| f.parent())
        .is_some_and(|p| p == root)
}
fn source_args(n: Ast, src: &str) -> Option<Vec<String>> {
    if n.kind() != "call_expression" || kids(n).count() != 2 {
        return None;
    }
    let suffix = child(n, "call_suffix")?;
    if kids(suffix).count() != 1 {
        return None;
    }
    let args = child(suffix, "value_arguments")?;
    kids(args)
        .map(|a| {
            if a.kind() != "value_argument" || kids(a).count() != 1 {
                return None;
            }
            let v = kids(a).next()?;
            match v.kind() {
                "string_literal" if kids(v).all(|c| c.kind() == "string_content") => {
                    Some("String".into())
                }
                "integer_literal"
                    if txt(v, src).bytes().all(|c| c.is_ascii_digit())
                        && txt(v, src).parse::<i32>().is_ok() =>
                {
                    Some("Int".into())
                }
                "boolean_literal" => Some("Boolean".into()),
                _ => None,
            }
        })
        .collect()
}
fn import_bindings(root: Ast, src: &str) -> Option<BTreeMap<String, Vec<String>>> {
    let mut imports = BTreeMap::<String, Vec<String>>::new();
    if let Some(list) = child(root, "import_list") {
        for n in kids(list) {
            if n.kind() != "import_header" || txt(n, src).contains('*') {
                return None;
            }
            let Some(id) = child(n, "identifier") else {
                return None;
            };
            let full = txt(id, src);
            if !full.split('.').all(ident) {
                return None;
            }
            let alias = child(n, "import_alias")
                .and_then(|a| kids(a).next())
                .map(|a| txt(a, src))
                .or_else(|| full.rsplit('.').next());
            let Some(alias) = alias.filter(|a| ident(a)) else {
                return None;
            };
            imports.entry(alias.into()).or_default().push(full.into());
        }
    }
    Some(imports)
}
// Escaped source identifiers with the same ordinary ASCII spelling are
// competing declarations, never eligible source certificates themselves.
fn census_ident(s: &str) -> Option<&str> {
    if ident(s) {
        return Some(s);
    }
    let inner = s.strip_prefix('`')?.strip_suffix('`')?;
    let mut chars = inner.bytes();
    let first = chars.next()?;
    ((first.is_ascii_alphabetic() || first == b'_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == b'_'))
    .then_some(inner)
}
fn census_package(s: &str) -> Option<String> {
    Some(
        s.split('.')
            .map(census_ident)
            .collect::<Option<Vec<_>>>()?
            .join("."),
    )
}
impl Kmp {
    pub(super) fn census(&mut self, f: &GraphFile) {
        let Some(sc) = scope(&f.path) else {
            return;
        };
        if f.language == "java" {
            self.aliases.census_java(f, &sc);
            return;
        }
        if f.language != "kotlin" {
            return;
        }
        for n in &f.nodes {
            if !matches!(
                n.kind.as_str(),
                "function" | "class" | "interface" | "enum" | "type_alias" | "object"
            ) {
                continue;
            }
            if let Some((pkg, name)) = n.qualified_name.split_once("::") {
                if let (Some(pkg), Some(name)) = (census_package(pkg), census_ident(name)) {
                    if PRIMITIVES.contains(&name) {
                        self.primitive_conflicts.insert((sc.0.clone(), pkg.clone()));
                    }
                    self.census
                        .entry((sc.clone(), format!("{pkg}.{name}")))
                        .or_default()
                        .push(n.id.clone());
                }
            }
        }
        // If a file is admitted through an unsupported grammar recovery,
        // this source-set is opaque until a complete CST scan succeeds.
        if !f.diagnostics.is_empty() {
            self.opaque.insert(sc);
        }
    }
    pub(super) fn scan(&mut self, f: &GraphFile, root: Ast, src: &str) {
        let Some(sc) = scope(&f.path) else {
            return;
        };
        let Some(pkg) = package(root, src) else {
            return;
        };
        if root.has_error() {
            self.opaque.insert(sc);
            return;
        }
        let primitive_opaque = primitive_import_conflict(root, src);
        if !primitive_opaque {
            self.aliases.scan(f, root, src, &sc, &pkg);
        }
        for n in kids(root) {
            if primitive_opaque {
                continue;
            }
            let Some(r) = role(n, src) else {
                continue;
            };
            if (r == Role::Expect) != (sc.1 == "commonMain") {
                continue;
            }
            let Some(s) = shape(n, src, r) else {
                continue;
            };
            let (kind, idkind) = match &s {
                Shape::Class(_) => ("class", "type_identifier"),
                Shape::Function(_) => ("function", "simple_identifier"),
            };
            let Some(id) = child(n, idkind) else {
                continue;
            };
            let name = txt(id, src);
            let (line, col) = point(n, src);
            let mut candidates = f.nodes.iter().filter(|row| {
                row.kind == kind
                    && row.qualified_name == format!("{pkg}::{name}")
                    && row.start_line == line
                    && row.start_column == col
                    && row.end_line == n.end_position().row as u32 + 1
            });
            let Some(node) = candidates.next() else {
                continue;
            };
            if candidates.next().is_some()
                || f.nodes.iter().filter(|n| n.id == node.id).count() != 1
            {
                continue;
            }
            self.defs.insert(
                (sc.clone(), format!("{pkg}.{name}")),
                Def {
                    id: node.id.clone(),
                    path: f.path.clone(),
                    role: r,
                    shape: s,
                    line,
                    col,
                },
            );
        }
        if sc.1 != "commonMain" {
            return;
        }
        let Some(imports) = import_bindings(root, src) else {
            return;
        };
        let mut masked = BTreeSet::new();
        let mut calls = BTreeMap::<(u32, u32, &str), Vec<String>>::new();
        let mut pending = vec![root];
        while let Some(n) = pending.pop() {
            pending.extend(kids(n));
            if matches!(
                n.kind(),
                "parameter"
                    | "class_parameter"
                    | "variable_declaration"
                    | "function_declaration"
                    | "class_declaration"
                    | "type_parameter"
                    | "type_alias"
                    | "catch_block"
            ) {
                if let Some(id) =
                    child(n, "simple_identifier").or_else(|| child(n, "type_identifier"))
                {
                    masked.insert(txt(id, src));
                }
            }
            if n.kind() == "call_expression" && direct_top_level_call(n, root) {
                if let Some(callee) = kids(n).next().filter(|v| v.kind() == "simple_identifier") {
                    let name = txt(callee, src);
                    if let Some(args) = source_args(n, src) {
                        let (l, c) = point(n, src);
                        calls.insert((l, c, name), args);
                    }
                }
            }
        }
        for r in &f.references {
            if r.source_file_path.as_deref().is_some_and(|p| p != f.path) {
                continue;
            }
            let (key, args) = match r.reference_kind.as_str() {
                "imports"
                    if imports
                        .values()
                        .any(|v| matches!(v.as_slice(),[one]if one==&r.reference_name)) =>
                {
                    (r.reference_name.clone(), None)
                }
                "calls" if !masked.contains(r.reference_name.as_str()) => {
                    let Some([q]) = imports.get(&r.reference_name).map(Vec::as_slice) else {
                        continue;
                    };
                    let Some(args) = calls.get(&(r.line, r.column, &r.reference_name)) else {
                        continue;
                    };
                    (q.clone(), Some(args.clone()))
                }
                _ => continue,
            };
            self.uses.push(Use {
                scope: sc.clone(),
                path: f.path.clone(),
                key,
                raw: r.clone(),
                args,
            });
        }
    }
    fn unique_id(&self, k: &Key, id: &str) -> bool {
        if self.opaque.contains(&k.0) {
            return false;
        }
        let Some((pkg, _)) = k.1.rsplit_once('.') else {
            return false;
        };
        // Primitive type spellings must remain unambiguous in the module.
        if self
            .primitive_conflicts
            .contains(&(k.0 .0.clone(), pkg.into()))
        {
            return false;
        }
        self.census
            .get(k)
            .is_some_and(|ids| matches!(ids.as_slice(),[one]if one==id))
    }
    fn unique(&self, k: &Key) -> Option<&Def> {
        let d = self.defs.get(k)?;
        self.unique_id(k, &d.id).then_some(d)
    }
    pub(super) fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut out = self.aliases.apply(&self, covered);
        for (k, a) in &self.defs {
            if a.role != Role::Actual || covered.contains(a.path.as_str()) {
                continue;
            }
            let common = ((k.0 .0.clone(), "commonMain".into()), k.1.clone());
            let (Some(a), Some(e)) = (self.unique(k), self.unique(&common)) else {
                continue;
            };
            if e.role != Role::Expect || e.shape != a.shape || covered.contains(e.path.as_str()) {
                continue;
            }
            out.entry(e.path.clone()).or_default().push(Edge{source:e.id.clone(),target:a.id.clone(),kind:"references".into(),line:Some(e.line),column:Some(e.col),provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"kotlin-source-set-declaration","synthesizedBy":"kotlin-expect-actual","sourceSet":k.0.1,"runtimeVerified":false,"classpathVerified":false})});
        }
        for s in &self.uses {
            let Some(d) = self.unique(&(s.scope.clone(), s.key.clone())) else {
                continue;
            };
            if d.role != Role::Expect
                || covered.contains(s.path.as_str())
                || covered.contains(d.path.as_str())
            {
                continue;
            }
            let kind = match (&s.args, &d.shape) {
                (None, _) => "imports",
                (Some(args), Shape::Function(sig))
                    if args.len() == sig.params.len()
                        && args.iter().zip(&sig.params).all(|(a, (_, t))| a == t) =>
                {
                    "calls"
                }
                _ => continue,
            };
            out.entry(s.path.clone()).or_default().push(Edge{source:s.raw.from_node_id.clone(),target:d.id.clone(),kind:kind.into(),line:Some(s.raw.line),column:Some(s.raw.column),provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"kotlin-common-source-import","runtimeVerified":false,"classpathVerified":false})});
        }
        out
    }
}
