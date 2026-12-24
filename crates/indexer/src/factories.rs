//! Closed-scope result types for native Rust associated functions and Go
//! package functions. This is intentionally not a type checker: unresolved
//! external/generic/multi-value/async results must not turn into bare matches.
use cg_core::{GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;
mod site;
use site::{Arity, DeclaredArity};

fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'s>(n: Node<'_>, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn name<'s>(n: Node<'_>, field: &str, s: &'s str) -> Option<&'s str> {
    let token = n.child_by_field_name(field)?;
    let s = text(token, s);
    super::resolution::ident(s).then_some(s)
}
fn ty<'s>(n: Node<'_>, src: &'s str, go: bool) -> Option<&'s str> {
    let n = if go && n.kind() == "pointer_type" {
        n.named_child(0)?
    } else {
        n
    };
    (n.kind() == "type_identifier").then(|| text(n, src))
}
/// Only non-exported, package-level variables initialized by a single func literal.
fn go_global_var(n: Node<'_>, root: Node<'_>) -> bool {
    let Some(mut p) = n.parent() else {
        return false;
    };
    if p.kind() == "var_spec_list" {
        let Some(parent) = p.parent() else {
            return false;
        };
        p = parent;
    }
    p.kind() == "var_declaration" && p.parent() == Some(root)
}
fn global_names<'s>(n: Node<'_>, s: &'s str) -> Vec<&'s str> {
    (0..n.child_count())
        .filter(|&i| n.field_name_for_child(i as u32) == Some("name"))
        .filter_map(|i| n.child(i))
        .filter(|n| n.kind() == "identifier")
        .map(|n| text(n, s))
        .collect()
}
fn empty_field(n: Node<'_>, field: &str) -> bool {
    n.child_by_field_name(field)
        .is_some_and(|p| kids(p).next().is_none())
}
fn literal_result<'s>(spec: Node<'_>, s: &'s str) -> Option<(&'s str, bool)> {
    if spec.child_by_field_name("type").is_some() {
        return None;
    }
    let v = spec.child_by_field_name("value")?;
    let mut list = kids(v);
    let f = list.next()?;
    if list.next().is_some() || f.kind() != "func_literal" || !empty_field(f, "parameters") {
        return None;
    }
    let r = f.child_by_field_name("result")?;
    Some((ty(r, s, true)?, r.kind() == "pointer_type"))
}
fn mutation_names(n: Node<'_>, src: &str, out: &mut BTreeSet<String>) {
    let mut stack = vec![n];
    while let Some(n) = stack.pop() {
        match n.kind() {
            "identifier" => {
                out.insert(text(n, src).into());
            }
            "parenthesized_expression" | "expression_list" => stack.extend(kids(n)),
            _ => {}
        }
    }
}
#[derive(Clone)]
struct Factory {
    path: String,
    result: String,
    pointer: bool,
    arity: Option<DeclaredArity>,
}
#[derive(Clone)]
struct Member {
    id: String,
    pointer: bool,
    arity: Option<DeclaredArity>,
}
struct Parent {
    name: String,
    pointer: bool,
}
type Members = BTreeMap<(String, String), Vec<Member>>;
#[derive(Default)]
struct Scope {
    types: BTreeMap<String, Vec<String>>,
    builtin_underlying: BTreeMap<String, String>,
    package_names: BTreeMap<String, usize>,
    opaque_types: BTreeSet<String>,
    factories: BTreeMap<String, Vec<Factory>>,
    members: Members,
    parents: BTreeMap<String, Vec<Parent>>,
    blockers: BTreeSet<(String, String)>,
    literal_origins: BTreeMap<String, Vec<String>>,
    mutated: BTreeSet<String>,
}
type CallSites = BTreeMap<(u32, u32, String), Vec<Arity>>;
#[derive(Default)]
pub struct Groups {
    groups: BTreeMap<String, Scope>,
    files: BTreeMap<String, (String, BTreeSet<String>)>,
    nested_module_sites: BTreeSet<(String, u32, u32)>,
    sites: BTreeMap<String, CallSites>,
}
fn add_method(
    scope: &mut Scope,
    owner: &str,
    n: Node<'_>,
    src: &str,
    ids: &BTreeMap<(&str, u32), Vec<&str>>,
    go: bool,
    pointer: bool,
    unproved: bool,
) {
    let Some(method) = name(n, "name", src) else {
        return;
    };
    let q = format!("{owner}::{method}");
    let Some([id]) = ids
        .get(&(q.as_str(), n.start_position().row as u32 + 1))
        .map(Vec::as_slice)
    else {
        // A missing/ambiguous row is not a license to promote a parent's method.
        scope.blockers.insert((owner.into(), method.into()));
        return;
    };
    scope
        .members
        .entry((owner.into(), method.into()))
        .or_default()
        .push(Member {
            id: (*id).into(),
            pointer,
            arity: if unproved {
                None
            } else {
                site::declared(n, src, go, true)
            },
        });
}
impl Groups {
    pub fn add(&mut self, file: &GraphFile, src: &str, pkg: Option<&str>, root: Node) {
        let go = file.language == "go";
        let key = if go {
            let Some(pkg) = pkg else { return };
            format!(
                "go:{}/{}",
                file.path.rsplit_once('/').map_or("", |t| t.0),
                pkg
            )
        } else if file.language == "rust" {
            format!("rust:{}", file.path)
        } else {
            return;
        };
        let go_unproved =
            go && (site::go_unproved(&file.path, src) || site::go_unknown_import(root, src));
        let file_unproved = !go && site::rust_file_unproved(root, src);
        let rust_unproved = |n| !go && (file_unproved || site::rust_unproved(n, src));
        let raw_sites: BTreeSet<_> = file
            .references
            .iter()
            .filter(|r| r.reference_kind == "calls" && r.reference_name.contains("()."))
            .map(|r| (r.line, r.column, r.reference_name.as_str()))
            .collect();
        if !go {
            // Inline modules introduce their own item/import namespace. Only the
            // file-root namespace is modeled here; never reach through a mod boundary.
            for (ix, off) in crate::lexical::reference_positions(
                src,
                file.references.iter().enumerate().filter(|(_, r)| {
                    r.reference_kind == "calls" && r.reference_name.contains("().")
                }),
            ) {
                let mut n = root.descendant_for_byte_range(off, off + 1);
                while let Some(node) = n {
                    if node.kind() == "mod_item" {
                        let site = &file.references[ix];
                        self.nested_module_sites.insert((
                            file.path.clone(),
                            site.line,
                            site.column,
                        ));
                        break;
                    }
                    n = node.parent();
                }
            }
        }
        let mut id_counts = BTreeMap::<&str, usize>::new();
        for n in &file.nodes {
            *id_counts.entry(&n.id).or_default() += 1;
        }
        let mut ids = BTreeMap::<(&str, u32), Vec<&str>>::new();
        for n in file.nodes.iter().filter(|n| {
            n.kind == "method"
                && n.file_path == file.path
                && n.language == file.language
                && id_counts.get(n.id.as_str()) == Some(&1)
        }) {
            ids.entry((&n.qualified_name, n.start_line))
                .or_default()
                .push(&n.id);
        }
        let scope = self.groups.entry(key.clone()).or_default();
        if go {
            for decl in kids(root) {
                match decl.kind() {
                    "function_declaration" => {
                        if let Some(n) = name(decl, "name", src) {
                            *scope.package_names.entry(n.into()).or_default() += 1;
                        }
                    }
                    "type_declaration" => {
                        for n in kids(decl).filter_map(|x| name(x, "name", src)) {
                            *scope.package_names.entry(n.into()).or_default() += 1;
                        }
                    }
                    "var_declaration" | "const_declaration" => {
                        let mut pending = vec![decl];
                        while let Some(n) = pending.pop() {
                            match n.kind() {
                                "var_spec" | "const_spec" => {
                                    for x in global_names(n, src) {
                                        *scope.package_names.entry(x.into()).or_default() += 1;
                                    }
                                }
                                "var_declaration" | "const_declaration" | "var_spec_list"
                                | "const_spec_list" => pending.extend(kids(n)),
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut rust_traits = BTreeMap::<&str, usize>::new();
        let mut opaque_traits = BTreeSet::new();
        if !go {
            for t in kids(root).filter(|x| x.kind() == "trait_item") {
                if let Some(n) = name(t, "name", src) {
                    *rust_traits.entry(n).or_default() += 1;
                    if rust_unproved(t) || t.child_by_field_name("type_parameters").is_some() {
                        opaque_traits.insert(n);
                    }
                }
            }
        }
        let mut shadow = BTreeSet::<String>::new();
        let mut stack = vec![root];
        while let Some(n) = stack.pop() {
            stack.extend(kids(n));
            // File-level veto is intentionally conservative: an ident shadowed
            // in a sibling function may cause a miss but never an invented link.
            let mut vars = vec![];
            if n.kind() == "call_expression" && !go_unproved {
                if let Some((key, arity)) = site::call(n, src, go).filter(|(k, _)| {
                    raw_sites.contains(&(k.0, k.1, k.2.as_str())) && !rust_unproved(n)
                }) {
                    self.sites
                        .entry(file.path.clone())
                        .or_default()
                        .entry(key)
                        .or_default()
                        .push(arity);
                }
            }
            if go {
                if n.kind() == "var_spec" && go_global_var(n, root) {
                    let ns = global_names(n, src);
                    let result = (ns.len() == 1).then(|| literal_result(n, src)).flatten();
                    for k in ns {
                        // Nonliteral and duplicate package declarations still count against uniqueness.
                        scope
                            .literal_origins
                            .entry(k.into())
                            .or_default()
                            .push(file.path.clone());
                        let concrete = k
                            .as_bytes()
                            .first()
                            .is_some_and(u8::is_ascii_lowercase)
                            .then_some(result)
                            .flatten();
                        scope.factories.entry(k.into()).or_default().push(Factory {
                            path: file.path.clone(),
                            result: concrete.map_or("", |t| t.0).into(),
                            pointer: concrete.is_some_and(|t| t.1),
                            arity: (!go_unproved && concrete.is_some())
                                .then_some(DeclaredArity::Fixed(0)),
                        });
                    }
                    continue;
                }
                let write = match n.kind() {
                    "assignment_statement" | "range_clause" | "receive_statement" => {
                        n.child_by_field_name("left")
                    }
                    "unary_expression"
                        if n.child_by_field_name("operator")
                            .is_some_and(|op| text(op, src) == "&") =>
                    {
                        n.child_by_field_name("operand")
                    }
                    _ => None,
                };
                if let Some(v) = write {
                    mutation_names(v, src, &mut scope.mutated);
                }
            }
            match n.kind() {
                "parameter_declaration"
                | "variadic_parameter_declaration"
                | "var_spec"
                | "const_spec"
                    if go =>
                {
                    for i in 0..n.child_count() {
                        if n.field_name_for_child(i as u32) == Some("name") {
                            if let Some(v) = n.child(i) {
                                vars.push(v)
                            }
                        }
                    }
                }
                "type_switch_statement" if go => {
                    vars.extend(n.child_by_field_name("alias"));
                }
                "import_spec" if go => {
                    if let Some(alias) = n.child_by_field_name("name") {
                        vars.push(alias);
                    } else if !go_unproved {
                        if let Some(path) = n.child_by_field_name("path") {
                            if let Some(id) =
                                text(path, src).trim_matches(['"', '`']).rsplit('/').next()
                            {
                                shadow.insert(id.into());
                            }
                        }
                    }
                }
                "short_var_declaration" | "range_clause" | "receive_statement" if go => {
                    if let Some(v) = n.child_by_field_name("left") {
                        vars.push(v)
                    }
                }
                "type_parameter" | "const_parameter" if !go => {
                    if let Some(v) = n.child_by_field_name("name") {
                        vars.push(v)
                    }
                }
                "struct_item" | "enum_item" | "type_item" | "trait_item"
                    if !go && n.parent().is_some_and(|p| p != root) =>
                {
                    if let Some(v) = n.child_by_field_name("name") {
                        vars.push(v)
                    }
                }
                "use_declaration" if !go && n.parent().is_some_and(|p| p != root) => {
                    if let Some(v) = n.child_by_field_name("argument") {
                        vars.push(v)
                    }
                }
                _ => (),
            }
            while let Some(v) = vars.pop() {
                if matches!(v.kind(), "identifier" | "type_identifier") {
                    shadow.insert(text(v, src).into());
                } else {
                    vars.extend(kids(v));
                }
            }
        }
        if go {
            for n in kids(root) {
                match n.kind() {
                    "type_declaration" => {
                        for decl in kids(n) {
                            let Some(t) = name(decl, "name", src) else {
                                continue;
                            };
                            scope
                                .types
                                .entry(t.into())
                                .or_default()
                                .push(file.path.clone());
                            let unknown_underlying =
                                decl.child_by_field_name("type")
                                    .is_none_or(|n| match n.kind() {
                                        "type_identifier" => !matches!(
                                            text(n, src),
                                            "bool"
                                                | "string"
                                                | "byte"
                                                | "rune"
                                                | "int"
                                                | "int8"
                                                | "int16"
                                                | "int32"
                                                | "int64"
                                                | "uint"
                                                | "uint8"
                                                | "uint16"
                                                | "uint32"
                                                | "uint64"
                                                | "uintptr"
                                                | "float32"
                                                | "float64"
                                                | "complex64"
                                                | "complex128"
                                        ),
                                        "interface_type" | "qualified_type" | "generic_type"
                                        | "pointer_type" => true,
                                        _ => false,
                                    });
                            if !unknown_underlying {
                                if let Some(underlying) = decl
                                    .child_by_field_name("type")
                                    .filter(|n| n.kind() == "type_identifier")
                                {
                                    scope
                                        .builtin_underlying
                                        .insert(t.into(), text(underlying, src).into());
                                }
                            }
                            if go_unproved
                                || unknown_underlying
                                || decl.kind() != "type_spec"
                                || decl.child_by_field_name("type_parameters").is_some()
                            {
                                scope.opaque_types.insert(t.into());
                            }
                            let Some(st) = decl
                                .child_by_field_name("type")
                                .filter(|st| st.kind() == "struct_type")
                            else {
                                continue;
                            };
                            let Some(body) =
                                kids(st).find(|b| b.kind() == "field_declaration_list")
                            else {
                                continue;
                            };
                            for f in kids(body).filter(|n| n.kind() == "field_declaration") {
                                if f.child_by_field_name("name").is_some() {
                                    for i in 0..f.child_count() {
                                        if f.field_name_for_child(i as u32) == Some("name") {
                                            if let Some(v) = f.child(i) {
                                                scope
                                                    .blockers
                                                    .insert((t.into(), text(v, src).into()));
                                            }
                                        }
                                    }
                                } else {
                                    // The Go grammar represents an embedded `*T` with an
                                    // unnamed `*` token, not with a pointer_type node.
                                    let parent = f
                                        .child_by_field_name("type")
                                        .filter(|n| n.kind() == "type_identifier")
                                        .map(|n| text(n, src))
                                        .unwrap_or("");
                                    let pointer = (0..f.child_count())
                                        .any(|i| f.child(i).is_some_and(|n| n.kind() == "*"));
                                    // An embedded field has its own selector name, too.
                                    if !parent.is_empty() {
                                        scope.blockers.insert((t.into(), parent.into()));
                                    }
                                    scope.parents.entry(t.into()).or_default().push(Parent {
                                        name: parent.into(),
                                        pointer,
                                    });
                                }
                            }
                        }
                    }
                    "function_declaration" => {
                        if let Some(f) = name(n, "name", src) {
                            scope.factories.entry(f.into()).or_default().push(Factory {
                                path: file.path.clone(),
                                result: n
                                    .child_by_field_name("result")
                                    .filter(|_| n.child_by_field_name("type_parameters").is_none())
                                    .and_then(|t| ty(t, src, true))
                                    .unwrap_or("")
                                    .into(),
                                pointer: n
                                    .child_by_field_name("result")
                                    .is_some_and(|r| r.kind() == "pointer_type"),
                                arity: if go_unproved {
                                    None
                                } else {
                                    site::declared(n, src, true, false)
                                },
                            });
                        }
                    }
                    "method_declaration" => {
                        if let Some(recv) = n
                            .child_by_field_name("receiver")
                            .and_then(|r| r.named_child(0))
                            .and_then(|p| p.child_by_field_name("type"))
                            .and_then(|t| ty(t, src, true))
                        {
                            let pointer = n
                                .child_by_field_name("receiver")
                                .and_then(|p| p.named_child(0))
                                .and_then(|p| p.child_by_field_name("type"))
                                .is_some_and(|t| t.kind() == "pointer_type");
                            add_method(scope, recv, n, src, &ids, true, pointer, go_unproved);
                        }
                    }
                    _ => (),
                }
            }
        } else {
            for n in kids(root) {
                let unproved_impl = n.kind() == "impl_item"
                    && (n.child_by_field_name("type_parameters").is_some()
                        || n.child_by_field_name("trait").is_some_and(|tr| {
                            ty(tr, src, false).is_none_or(|t| {
                                rust_traits.get(t) != Some(&1) || opaque_traits.contains(t)
                            })
                        }));
                let t = match n.kind() {
                    "struct_item" | "enum_item" | "trait_item" | "union_item" | "type_item" => {
                        let Some(t) = name(n, "name", src) else {
                            continue;
                        };
                        scope
                            .types
                            .entry(t.into())
                            .or_default()
                            .push(file.path.clone());
                        if rust_unproved(n)
                            || n.child_by_field_name("type_parameters").is_some()
                            || n.kind() == "type_item"
                        {
                            scope.opaque_types.insert(t.into());
                        }
                        if n.kind() != "trait_item" {
                            continue;
                        }
                        t
                    }
                    "impl_item" => {
                        let Some(t) = name(n, "type", src) else {
                            continue;
                        };
                        if let Some(tr) = n.child_by_field_name("trait") {
                            scope.parents.entry(t.into()).or_default().push(Parent {
                                name: if rust_unproved(n) || unproved_impl {
                                    ""
                                } else {
                                    ty(tr, src, false).unwrap_or("")
                                }
                                .into(),
                                pointer: false,
                            });
                        };
                        t
                    }
                    _ => continue,
                };
                let Some(body) = n.child_by_field_name("body") else {
                    continue;
                };
                for fun in kids(body)
                    .filter(|f| matches!(f.kind(), "function_item" | "function_signature_item"))
                {
                    let Some(f) = name(fun, "name", src) else {
                        continue;
                    };
                    let Some(params) = fun.child_by_field_name("parameters") else {
                        continue;
                    };
                    if kids(params).any(|p| {
                        p.kind() == "self_parameter"
                            || p.child_by_field_name("pattern")
                                .is_some_and(|v| text(v, src) == "self")
                    }) {
                        if fun.kind() == "function_item" {
                            add_method(
                                scope,
                                t,
                                fun,
                                src,
                                &ids,
                                false,
                                false,
                                rust_unproved(fun) || unproved_impl,
                            )
                        } else {
                            scope.blockers.insert((t.into(), f.into()));
                        }
                    } else if n.kind() == "impl_item" && n.child_by_field_name("trait").is_none() {
                        let async_ = kids(fun)
                            .filter(|n| n.kind() == "function_modifiers")
                            .any(|n| text(n, src).split_whitespace().any(|w| w == "async"));
                        let target = if async_
                            || fun.child_by_field_name("type_parameters").is_some()
                            || n.child_by_field_name("type_parameters").is_some()
                        {
                            ""
                        } else {
                            fun.child_by_field_name("return_type")
                                .and_then(|r| ty(r, src, false))
                                .unwrap_or("")
                        };
                        scope
                            .factories
                            .entry(format!("{t}::{f}"))
                            .or_default()
                            .push(Factory {
                                path: file.path.clone(),
                                result: if target == "Self" { t } else { target }.into(),
                                pointer: false,
                                arity: if rust_unproved(fun) {
                                    None
                                } else {
                                    site::declared(fun, src, false, false)
                                },
                            });
                    }
                }
            }
        }
        self.files.insert(file.path.clone(), (key, shadow));
    }

    pub fn target(
        &self,
        file: &GraphFile,
        r: &Reference,
        covered: &BTreeSet<&str>,
    ) -> Option<String> {
        if r.reference_kind != "calls" {
            return None;
        }
        let (factory, method) = r.reference_name.split_once("().")?;
        if !super::resolution::ident(method) {
            return None;
        }
        let (key, shadow) = self.files.get(&file.path)?;
        let group = self.groups.get(key)?;
        let head = if file.language == "go" {
            if !super::resolution::ident(factory) || group.package_names.get(factory) != Some(&1) {
                return None;
            };
            if let Some(origins) = group.literal_origins.get(factory) {
                if origins.len() != 1 || origins[0] != file.path || group.mutated.contains(factory)
                {
                    return None;
                }
            }
            factory
        } else {
            let (t, f) = factory.split_once("::")?;
            if !super::resolution::ident(t)
                || !super::resolution::ident(f)
                || !group.types.get(t).is_some_and(|p| p.len() == 1)
                || group.opaque_types.contains(t)
            {
                return None;
            };
            t
        };
        if shadow.contains(head)
            || self
                .nested_module_sites
                .contains(&(file.path.clone(), r.line, r.column))
        {
            return None;
        }
        let [proof] = group.factories.get(factory)?.as_slice() else {
            return None;
        };
        let site = (r.line, r.column, r.reference_name.clone());
        let [arity] = self.sites.get(&file.path)?.get(&site)?.as_slice() else {
            return None;
        };
        if !proof.arity.is_some_and(|a| a.accepts(arity.inner))
            || covered.contains(proof.path.as_str())
        {
            return None;
        }
        let result = proof.result.as_str();
        let go = file.language == "go";
        if group.literal_origins.contains_key(factory) {
            // Preserve the deliberately direct, niladic func-literal profile.
            let [member] = group
                .members
                .get(&(proof.result.clone(), method.into()))?
                .as_slice()
            else {
                return None;
            };
            if arity.inner != 0
                || arity.outer != 0
                || proof.arity != Some(DeclaredArity::Fixed(0))
                || member.arity != Some(DeclaredArity::Fixed(0))
                || (member.pointer && !proof.pointer)
            {
                return None;
            }
        }
        let mut level = vec![(result, proof.pointer)];
        let mut seen = BTreeSet::new();
        while !level.is_empty() {
            let mut matches = vec![];
            let mut next = vec![];
            for (owner, pointer_route) in level {
                let [path] = group.types.get(owner)?.as_slice() else {
                    return None;
                };
                if covered.contains(path.as_str())
                    || (go
                        && group
                            .builtin_underlying
                            .get(owner)
                            .is_some_and(|n| group.package_names.contains_key(n)))
                    || (go && group.package_names.get(owner) != Some(&1))
                    || group.opaque_types.contains(owner)
                    || !seen.insert(owner)
                    || seen.len() > 128
                {
                    return None;
                }
                let key = (owner.to_string(), method.to_string());
                if group.blockers.contains(&key) {
                    return None;
                }
                if let Some(members) = group.members.get(&key) {
                    // Ineligible members still shadow a deeper declaration and
                    // remain competitors at this depth.
                    matches.extend(members.iter().map(|m| (m, pointer_route)));
                }
                if let Some(parents) = group.parents.get(owner) {
                    next.extend(
                        parents
                            .iter()
                            .map(|p| (p.name.as_str(), pointer_route || p.pointer)),
                    );
                }
            }
            if !matches.is_empty() {
                let [(m, pointer_route)] = matches.as_slice() else {
                    return None;
                };
                return (m.arity.is_some_and(|a| a.accepts(arity.outer))
                    && (!go || !m.pointer || *pointer_route))
                    .then(|| m.id.clone());
            }
            level = next;
        }
        None
    }
}
