use super::*;
pub(super) const NAMESPACE_CENSUS: &str = "csharp-block-namespace-types";
pub(super) const NAMESPACE_BASIS: &str = "csharp-block-namespace-nominal-declaration";
const MAX_NAMESPACE_NODES: usize = 32_768;

fn type_declaration(k: &str) -> bool {
    matches!(
        k,
        "class_declaration"
            | "struct_declaration"
            | "interface_declaration"
            | "record_declaration"
            | "record_struct_declaration"
            | "delegate_declaration"
            | "enum_declaration"
    )
}
fn namespace_spelling<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let spelling = txt(f(n, "name")?, s);
    (spelling.len() <= 512 && spelling.split('.').all(crate::resolution::ident)).then_some(spelling)
}

/// Separate conservative name census for the new namespace profile only.
/// Count every admitted type spelling (even nested/unsupported classes), not
/// just supported providers. A global using or escaped/opaque source cannot
/// establish a complete source-only declaration census.
pub(super) fn namespace_census(root: Node, s: &str) -> Option<Vec<String>> {
    if root.has_error() || s.contains("\\u") || s.contains("\\U") {
        return None;
    }
    let mut names = Vec::new();
    for (i, n) in deep(root).enumerate() {
        if i >= MAX_NAMESPACE_NODES
            || n.kind().starts_with("preproc_")
            || (n.kind() == "using_directive"
                && (token(n, "global") || txt(n, s).trim_start().starts_with("global")))
        {
            return None;
        }
        if type_declaration(n.kind()) {
            let name = name(n, "name", s)?;
            if !crate::resolution::ident(name) {
                return None;
            }
            names.push(name.into());
        } else if matches!(
            n.kind(),
            "namespace_declaration" | "file_scoped_namespace_declaration"
        ) {
            names.extend(namespace_spelling(n, s)?.split('.').map(str::to_owned));
        }
    }
    Some(names)
}

struct Owner {
    class_at: usize,
    method_at: usize,
    class: String,
    method: String,
}
pub(super) struct BlockNamespace {
    pub name: String,
    at: usize,
    owners: BTreeMap<usize, Owner>,
}
impl BlockNamespace {
    // Do not strip arbitrary namespace prefixes from graph labels: the caller
    // must use exactly this certified namespace and a direct class/method QN.
    pub(super) fn method_owner<'a>(&self, n: &'a cg_core::Node) -> Option<&'a str> {
        let prefix = format!("{}::", self.name);
        let local = n.qualified_name.strip_prefix(prefix.as_str())?;
        let (owner, method) = local.split_once("::")?;
        (n.kind == "method"
            && crate::resolution::ident(owner)
            && crate::resolution::ident(method)
            && n.name == method)
            .then_some(local)
    }
    pub(super) fn owns_site(
        &self,
        site: &Site,
        caller: &cg_core::Node,
        target: &cg_core::Node,
        file: &File,
        anchors: &Anchors,
        graph: &GraphFile,
    ) -> bool {
        (|| {
            let owner = self.owners.get(&site.at)?;
            let roots = graph
                .nodes
                .iter()
                .filter(|n| n.kind == "file")
                .collect::<Vec<_>>();
            let root = *single(&roots)?;
            let ns = *single(anchors.get(&(self.at, self.name.as_str()))?)?;
            let contains = |a: &cg_core::Node, b: &cg_core::Node| {
                graph
                    .edges
                    .iter()
                    .filter(|e| e.kind == "contains" && e.target == b.id)
                    .map(|e| e.source.as_str())
                    .eq([a.id.as_str()])
            };
            let owns_class = |class: &cg_core::Node, name: &str| {
                class.kind == "class"
                    && class.name == name
                    && class.qualified_name == format!("{}::{name}", self.name)
                    && contains(ns, class)
            };
            let cls = *single(anchors.get(&(owner.class_at, owner.class.as_str()))?)?;
            let method = *single(anchors.get(&(owner.method_at, owner.method.as_str()))?)?;
            let (dst_name, _) = self.method_owner(target)?.split_once("::")?;
            let dst = single(file.types.get(dst_name)?)?.as_ref()?;
            let dst_cls = *single(anchors.get(&(dst.at, dst_name))?)?;
            Some(
                root.file_path == graph.path
                    && ns.kind == "namespace"
                    && ns.qualified_name == self.name
                    && contains(root, ns)
                    && owns_class(cls, &owner.class)
                    && caller.id == method.id
                    && self.method_owner(caller)? == format!("{}::{}", owner.class, owner.method)
                    && contains(cls, caller)
                    && owns_class(dst_cls, dst_name)
                    && contains(dst_cls, target)
                    && [ns, cls, caller, dst_cls, target]
                        .into_iter()
                        .all(|n| n.file_path == graph.path),
            )
        })()
        .unwrap_or(false)
    }
}
fn block_namespace<'t>(root: Node<'t>, s: &str) -> Option<(Node<'t>, Node<'t>, BlockNamespace)> {
    let ns = *single(&kids(root).collect::<Vec<_>>())?;
    if ns.kind() != "namespace_declaration" {
        return None;
    }
    let body = f(ns, "body")?;
    if body.kind() != "declaration_list" || kids(body).any(|n| n.kind() != "class_declaration") {
        return None;
    }
    Some((
        ns,
        body,
        BlockNamespace {
            name: namespace_spelling(ns, s)?.into(),
            at: ns.start_byte(),
            owners: BTreeMap::new(),
        },
    ))
}
fn namespace_call_owner(n: Node, scope: Node, s: &str) -> Option<Owner> {
    let mut p = n.parent()?;
    loop {
        match p.kind() {
            "method_declaration" => {
                let c = p.parent()?.parent()?;
                let body = f(p, "body")?;
                sig(p, s)?;
                if body.kind() != "block"
                    || n.start_byte() < body.start_byte()
                    || n.end_byte() > body.end_byte()
                    || c.kind() != "class_declaration"
                    || c.parent() != Some(scope)
                    || f(c, "body") != p.parent()
                {
                    return None;
                }
                return Some(Owner {
                    class_at: c.start_byte(),
                    method_at: p.start_byte(),
                    class: name(c, "name", s)?.into(),
                    method: name(p, "name", s)?.into(),
                });
            }
            "lambda_expression"
            | "anonymous_method_expression"
            | "local_function_statement"
            | "class_declaration" => return None,
            _ => p = p.parent()?,
        }
    }
}

fn modifiers<'s>(n: Node, s: &'s str) -> BTreeSet<&'s str> {
    kids(n)
        .filter(|c| c.kind() == "modifier")
        .map(|c| txt(c, s))
        .collect()
}
fn sig(n: Node, s: &str) -> Option<(Signature, bool)> {
    let mods = modifiers(n, s);
    if mods
        .iter()
        .any(|m| !matches!(*m, "public" | "internal" | "private" | "static"))
        || f(n, "type_parameters").is_some()
    {
        return None;
    }
    let mut args = vec![];
    for p in kids(f(n, "parameters")?) {
        let t = f(p, "type")?;
        if p.kind() != "parameter"
            || t.kind() != "identifier"
            || kids(p).count() != 2
            || token(p, "=")
        {
            return None;
        }
        args.push(arg("", txt(t, s), true))
    }
    Some((
        Signature {
            args,
            private: !mods.contains("public") && !mods.contains("internal"),
        },
        mods.contains("static"),
    ))
}
fn class(n: Node, s: &str) -> Option<Class> {
    if kids(n).any(|p| {
        matches!(
            p.kind(),
            "base_list" | "type_parameter_list" | "parameter_list" | "attribute_list"
        )
    }) || modifiers(n, s)
        .iter()
        .any(|m| !matches!(*m, "public" | "internal" | "sealed" | "file"))
    {
        return None;
    }
    let mut c = Class::new(n);
    let body = f(n, "body")?;
    let cs: Vec<_> = kids(body)
        .filter(|p| p.kind() == "constructor_declaration")
        .collect();
    c.construct = if cs.is_empty() {
        Some(Signature {
            args: vec![],
            private: false,
        })
    } else {
        single(&cs)
            .and_then(|p| sig(*p, s))
            .filter(|(_, stat)| !*stat)
            .map(|(sig, _)| sig)
    };
    for m in kids(body) {
        let Some(k) = name(m, "name", s) else {
            continue;
        };
        if m.kind() == "constructor_declaration" {
            continue;
        }
        let fun = (|| {
            if m.kind() != "method_declaration" || f(m, "body").is_none() {
                return None;
            }
            let (sig, factory) = sig(m, s)?;
            let result = if factory {
                let t = f(m, "returns")?;
                if t.kind() != "identifier" {
                    return None;
                }
                Some(txt(t, s).into())
            } else {
                None
            };
            Some(Fun {
                at: m.start_byte(),
                sig,
                factory,
                result,
            })
        })();
        c.add(k, fun);
    }
    Some(c)
}
fn call(n: Node, s: &str) -> Option<Site> {
    let outer = f(n, "function")?;
    if outer.kind() != "member_access_expression" || kids(f(n, "arguments")?).next().is_some() {
        return None;
    }
    let member = name(outer, "name", s)?;
    let inner = f(outer, "expression")?;
    if inner.kind() != "invocation_expression" {
        return None;
    }
    let head = f(inner, "function")?;
    if head.kind() != "member_access_expression" {
        return None;
    }
    let owner = name(head, "expression", s)?;
    let factory = name(head, "name", s)?;
    let mut args = vec![];
    for v in kids(f(inner, "arguments")?) {
        let x = kids(v).next()?;
        if kids(v).count() != 1
            || v.kind() != "argument"
            || x.kind() != "object_creation_expression"
            || kids(f(x, "arguments")?).next().is_some()
            || f(x, "initializer").is_some()
        {
            return None;
        }
        args.push(arg("", name(x, "type", s)?, true))
    }
    Some(Site {
        at: n.start_byte(),
        first: owner.into(),
        factory: Some(factory.into()),
        args,
        member: Some(member.into()),
    })
}
pub(super) fn scan(root: Node, s: &str, file: &mut File, sites: &mut Vec<Site>) {
    let block = block_namespace(root, s);
    let (namespace, scope) = if let Some((ns, body, proof)) = block {
        file.csharp_namespace = Some(proof);
        (Some(ns), body)
    } else {
        (None, root)
    };
    for c in kids(scope).filter(|n| n.kind() == "class_declaration") {
        if let Some(k) = name(c, "name", s) {
            file.add(k, class(c, s));
        }
    }
    for n in deep(root) {
        let k = n.kind();
        if k.starts_with("preproc_")
            || matches!(
                k,
                "using_directive" | "extern_alias_directive" | "file_scoped_namespace_declaration"
            )
            || (k == "namespace_declaration" && Some(n) != namespace)
            || (namespace.is_some() && type_declaration(k) && n.parent() != Some(scope))
        {
            file.external = true;
        }
        if matches!(
            k,
            "variable_declarator"
                | "parameter"
                | "property_declaration"
                | "local_function_statement"
                | "type_parameter"
                | "single_variable_designation"
                | "method_declaration"
                | "event_declaration"
                | "foreach_statement"
        ) || ((if namespace.is_some() {
            type_declaration(k)
        } else {
            matches!(
                k,
                "class_declaration"
                    | "struct_declaration"
                    | "interface_declaration"
                    | "record_declaration"
                    | "delegate_declaration"
                    | "enum_declaration"
            )
        }) && n.parent() != Some(scope))
        {
            if let Some(k) = name(n, "name", s) {
                file.shadows.insert(k.into());
            }
        }
        if k == "invocation_expression" {
            if let Some(site) = call(n, s) {
                if let Some(proof) = &mut file.csharp_namespace {
                    let Some(owner) = namespace_call_owner(n, scope, s) else {
                        continue;
                    };
                    proof.owners.insert(site.at, owner);
                }
                sites.push(site)
            }
        }
    }
}

/// Only a non-overlapping lexical lifetime is accepted: one implicit local
/// initialized by a plain niladic constructor and immediately used as receiver.
pub(super) fn locals(
    root: Node,
    s: &str,
    mut namespace: Option<&mut BlockNamespace>,
) -> Vec<(Site, String, Option<usize>)> {
    let mut out = vec![];
    let scope = if let Some(proof) = namespace.as_deref() {
        let Some((_, body, same)) = block_namespace(root, s) else {
            return out;
        };
        if proof.at != same.at || proof.name != same.name {
            return out;
        }
        body
    } else {
        root
    };
    for c in kids(scope).filter(|n| n.kind() == "class_declaration") {
        let Some(members) = f(c, "body") else {
            continue;
        };
        for m in kids(members).filter(|n| n.kind() == "method_declaration") {
            let row = (|| {
                let (signature, _) = sig(m, s)?;
                if !signature.args.is_empty() {
                    return None;
                }
                let b = f(m, "body")?;
                let stmts: Vec<_> = kids(b).collect();
                let [decl, stmt] = stmts.as_slice() else {
                    return None;
                };
                if decl.kind() != "local_declaration_statement"
                    || stmt.kind() != "expression_statement"
                {
                    return None;
                }
                let v = single(&kids(*decl).collect::<Vec<_>>()).copied()?;
                if v.kind() != "variable_declaration"
                    || f(v, "type")?.kind() != "implicit_type"
                    || kids(v).count() != 2
                {
                    return None;
                }
                let item = child(v, "variable_declarator")?;
                let local = name(item, "name", s)?;
                if kids(item).count() != 2 {
                    return None;
                }
                let make = child(item, "object_creation_expression")?;
                if kids(make).count() != 2 || kids(f(make, "arguments")?).next().is_some() {
                    return None;
                }
                let t = name(make, "type", s)?;
                let call = single(&kids(*stmt).collect::<Vec<_>>()).copied()?;
                if call.kind() != "invocation_expression"
                    || kids(f(call, "arguments")?).next().is_some()
                {
                    return None;
                }
                let sel = f(call, "function")?;
                if sel.kind() != "member_access_expression" || name(sel, "expression", s)? != local
                {
                    return None;
                }
                let method = name(sel, "name", s)?;
                let construction = if let Some(proof) = namespace.as_deref_mut() {
                    let owner = namespace_call_owner(call, scope, s)?;
                    if proof.owners.contains_key(&call.start_byte()) {
                        return None;
                    }
                    proof.owners.insert(call.start_byte(), owner);
                    Some(make.start_byte())
                } else {
                    None
                };
                Some((
                    Site {
                        at: call.start_byte(),
                        first: t.into(),
                        factory: None,
                        args: vec![],
                        member: Some(method.into()),
                    },
                    format!("{local}.{method}"),
                    construction,
                ))
            })();
            out.extend(row);
        }
    }
    out
}

// A real type or global alias named var can win over contextual type inference.
// This pass has no assembly classpath, so unknown global alias scopes fail closed.
pub(super) fn opaque_var_spelling(root: Node, s: &str) -> bool {
    deep(root).any(|n| {
        (n.kind() == "using_directive" && token(n, "global"))
            || (matches!(
                n.kind(),
                "class_declaration"
                    | "interface_declaration"
                    | "enum_declaration"
                    | "struct_declaration"
                    | "record_declaration"
                    | "delegate_declaration"
                    | "type_parameter"
            ) && name(n, "name", s) == Some("var"))
    })
}
