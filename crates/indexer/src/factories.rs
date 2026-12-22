//! Closed-scope result types for native Rust associated functions and Go
//! package functions. This is intentionally not a type checker: unresolved
//! external/generic/multi-value/async results must not turn into bare matches.
use cg_core::{GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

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
fn literal_site(n: Node<'_>, s: &str) -> Option<(u32, u32, String)> {
    if n.kind() != "call_expression" || !empty_field(n, "arguments") {
        return None;
    }
    let sel = n.child_by_field_name("function")?;
    if sel.kind() != "selector_expression" {
        return None;
    }
    let inner = sel.child_by_field_name("operand")?;
    if inner.kind() != "call_expression" || !empty_field(inner, "arguments") {
        return None;
    }
    let head = inner.child_by_field_name("function")?;
    let method = sel.child_by_field_name("field")?;
    if head.kind() != "identifier" || method.kind() != "field_identifier" {
        return None;
    }
    let point = n.start_position();
    let offset = n.start_byte();
    Some((
        point.row as u32 + 1,
        s[offset - point.column..offset].encode_utf16().count() as u32,
        format!("{}().{}", text(head, s), text(method, s)),
    ))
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
type Members = BTreeMap<(String, String), Vec<String>>;
#[derive(Default)]
struct Scope {
    types: BTreeMap<String, usize>,
    factories: BTreeMap<String, Vec<String>>,
    members: Members,
    parents: BTreeMap<String, Vec<String>>,
    blockers: BTreeSet<(String, String)>,
    literal_origins: BTreeMap<String, Vec<String>>,
    mutated: BTreeSet<String>,
    pointer_results: BTreeSet<String>,
    method_receiver: BTreeMap<(String, String), Vec<(bool, bool)>>,
}
#[derive(Default)]
pub struct Groups {
    groups: BTreeMap<String, Scope>,
    files: BTreeMap<String, (String, BTreeSet<String>)>,
    nested_module_sites: BTreeSet<(String, u32, u32)>,
    literal_calls: BTreeMap<String, BTreeSet<(u32, u32, String)>>,
}
fn add_method(
    scope: &mut Scope,
    owner: &str,
    n: Node<'_>,
    src: &str,
    ids: &BTreeMap<(&str, u32), Vec<&str>>,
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
        .push((*id).into());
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
        let mut ids = BTreeMap::<(&str, u32), Vec<&str>>::new();
        for n in file.nodes.iter().filter(|n| n.kind == "method") {
            ids.entry((&n.qualified_name, n.start_line))
                .or_default()
                .push(&n.id);
        }
        let scope = self.groups.entry(key.clone()).or_default();
        let mut shadow = BTreeSet::<String>::new();
        let mut stack = vec![root];
        while let Some(n) = stack.pop() {
            stack.extend(kids(n));
            // File-level veto is intentionally conservative: an ident shadowed
            // in a sibling function may cause a miss but never an invented link.
            let mut vars = vec![];
            if go {
                if let Some(site) = literal_site(n, src) {
                    self.literal_calls
                        .entry(file.path.clone())
                        .or_default()
                        .insert(site);
                }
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
                        if concrete.is_some_and(|t| t.1) {
                            scope.pointer_results.insert(k.into());
                        }
                        scope
                            .factories
                            .entry(k.into())
                            .or_default()
                            .push(concrete.map_or("", |t| t.0).into());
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
                    vars.extend(n.child_by_field_name("name"));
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
                            *scope.types.entry(t.into()).or_default() += 1;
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
                                    scope.parents.entry(t.into()).or_default().push(
                                        f.child_by_field_name("type")
                                            .and_then(|n| ty(n, src, true))
                                            .unwrap_or("")
                                            .into(),
                                    );
                                }
                            }
                        }
                    }
                    "function_declaration" => {
                        if let Some(f) = name(n, "name", src) {
                            if n.child_by_field_name("result")
                                .is_some_and(|r| r.kind() == "pointer_type")
                            {
                                scope.pointer_results.insert(f.into());
                            }
                            scope.factories.entry(f.into()).or_default().push(
                                n.child_by_field_name("result")
                                    .filter(|_| n.child_by_field_name("type_parameters").is_none())
                                    .and_then(|t| ty(t, src, true))
                                    .unwrap_or("")
                                    .into(),
                            );
                        }
                    }
                    "method_declaration" => {
                        if let Some(recv) = n
                            .child_by_field_name("receiver")
                            .and_then(|r| r.named_child(0))
                            .and_then(|p| p.child_by_field_name("type"))
                            .and_then(|t| ty(t, src, true))
                        {
                            if let Some(method) = name(n, "name", src) {
                                let r = n
                                    .child_by_field_name("receiver")
                                    .and_then(|p| p.named_child(0))
                                    .and_then(|p| p.child_by_field_name("type"));
                                scope
                                    .method_receiver
                                    .entry((recv.into(), method.into()))
                                    .or_default()
                                    .push((
                                        r.is_some_and(|t| t.kind() == "pointer_type"),
                                        empty_field(n, "parameters"),
                                    ));
                            }
                            add_method(scope, recv, n, src, &ids);
                        }
                    }
                    _ => (),
                }
            }
        } else {
            for n in kids(root) {
                let t = match n.kind() {
                    "struct_item" | "enum_item" | "trait_item" | "union_item" | "type_item" => {
                        let Some(t) = name(n, "name", src) else {
                            continue;
                        };
                        *scope.types.entry(t.into()).or_default() += 1;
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
                            scope
                                .parents
                                .entry(t.into())
                                .or_default()
                                .push(ty(tr, src, false).unwrap_or("").into());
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
                            add_method(scope, t, fun, src, &ids)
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
                            .push(if target == "Self" { t } else { target }.into());
                    }
                }
            }
        }
        self.files.insert(file.path.clone(), (key, shadow));
    }

    pub fn target(&self, file: &GraphFile, r: &Reference) -> Option<String> {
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
            if !super::resolution::ident(factory) {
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
                || group.types.get(t) != Some(&1)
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
        let [result] = group.factories.get(factory)?.as_slice() else {
            return None;
        };
        if group.literal_origins.contains_key(factory) {
            // The added literal path verifies both argument lists, a direct method on the
            // concrete result and Go's addressability rule. No promotion or varargs guess.
            let site = (r.line, r.column, r.reference_name.clone());
            if !self
                .literal_calls
                .get(&file.path)
                .is_some_and(|s| s.contains(&site))
            {
                return None;
            }
            let [(pointer, true)] = group
                .method_receiver
                .get(&(result.clone(), method.into()))?
                .as_slice()
            else {
                return None;
            };
            if *pointer && !group.pointer_results.contains(factory) {
                return None;
            }
        }
        let mut level = vec![result.as_str()];
        let mut seen = BTreeSet::new();
        while !level.is_empty() {
            let mut matches = vec![];
            let mut next = vec![];
            for owner in level {
                if group.types.get(owner) != Some(&1) || !seen.insert(owner) || seen.len() > 128 {
                    return None;
                }
                let key = (owner.to_string(), method.to_string());
                if group.blockers.contains(&key) {
                    return None;
                }
                if let Some(ids) = group.members.get(&key) {
                    // A named factory's non-pointer result is not addressable. When
                    // promotion through an embedded pointer is unproven, abstain.
                    if file.language == "go"
                        && !group.pointer_results.contains(factory)
                        && group
                            .method_receiver
                            .get(&key)
                            .is_some_and(|v| v.iter().any(|(pointer, _)| *pointer))
                    {
                        return None;
                    }
                    matches.extend(ids)
                }
                if let Some(parents) = group.parents.get(owner) {
                    next.extend(parents.iter().map(String::as_str))
                }
            }
            if !matches.is_empty() {
                return (matches.len() == 1).then(|| matches[0].clone());
            }
            level = next;
        }
        None
    }
}
