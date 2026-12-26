use super::*;
fn name<'s>(n: Ast<'_>, src: &'s str) -> Option<&'s str> {
    Some(text(n.child_by_field_name("name")?, src))
}
fn modifiers(n: Ast<'_>) -> Option<Ast<'_>> {
    kids(n).find(|n| n.kind() == "modifiers")
}
fn has(n: Ast<'_>, word: &str) -> bool {
    modifiers(n).is_some_and(|m| {
        (0..m.child_count())
            .filter_map(|i| m.child(i))
            .any(|x| x.kind() == word)
    })
}
fn annotations(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    modifiers(n)
        .into_iter()
        .flat_map(kids)
        .filter(|n| matches!(n.kind(), "annotation" | "marker_annotation"))
}
fn ann_name(n: Ast<'_>, u: &Unit) -> Option<String> {
    u.resolve(n.child_by_field_name("name")?)
}
fn literal<'s>(n: Ast<'_>, u: &Unit<'s>) -> Option<&'s str> {
    if n.kind() != "string_literal" {
        return None;
    }
    let inner = text(n, u.src).strip_prefix('"')?.strip_suffix('"')?;
    (!inner.contains(['\\', '\0', '\r', '\n', '"'])).then_some(inner)
}
fn arg<'s>(a: Ast<'_>, u: &Unit<'s>, allowed: &[&str]) -> Option<&'s str> {
    let list = a.child_by_field_name("arguments")?;
    let mut it = kids(list);
    let mut one = it.next()?;
    if it.next().is_some() {
        return None;
    }
    if one.kind() == "element_value_pair" {
        if !allowed.contains(&text(one.child_by_field_name("key")?, u.src)) {
            return None;
        }
        one = one.child_by_field_name("value")?;
    }
    literal(one, u)
}
pub(super) fn key(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 1024
        && s.split('.').all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        })
}
pub(super) fn normalized(s: &str) -> String {
    s.bytes()
        .filter(|c| !matches!(c, b'-' | b'_'))
        .map(|c| c.to_ascii_lowercase() as char)
        .collect()
}
pub(super) fn canonical(s: &str) -> bool {
    s.bytes()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'-'))
}
fn placeholder(s: &str) -> Option<&str> {
    let body = s.strip_prefix("${")?.strip_suffix('}')?;
    if body.contains(['{', '}']) {
        return None;
    }
    let k = body.split_once(':').map_or(body, |(k, _)| k);
    key(k).then_some(k)
}
fn config(
    f: &GraphFile,
    site: Ast,
    src: &str,
    k: &str,
    keys: BTreeSet<String>,
    prefix: bool,
) -> Config {
    let (line, col) = point(site, src);
    let tag = if prefix {
        "ConfigurationProperties"
    } else {
        "Value"
    };
    // Derived declaration identities retain the old canonical digest, but
    // use the synthetic annotation namespace rather than the extractor kind.
    let ordinary_id = cg_kernel::node_id(
        &f.path,
        "constant",
        &format!("spring:{tag}:{col}:{k}"),
        line,
    );
    let digest = ordinary_id
        .strip_prefix("constant:")
        .expect("node_id preserves its kind prefix");
    let namespace = if prefix { "spring-cp" } else { "spring-value" };
    Config {
        node: Node {
            id: format!("{namespace}:{digest}"),
            kind: "constant".into(),
            name: k.into(),
            qualified_name: format!("{}::@{tag}:{k}", f.path),
            file_path: f.path.clone(),
            language: "java".into(),
            start_line: line,
            end_line: line,
            start_column: col,
            end_column: col + 1,
            signature: None,
            metadata: serde_json::json!({"framework":"spring","annotation":tag,"runtimeVerified":false}),
            ..Default::default()
        },
        keys,
        prefix,
    }
}
pub(super) struct Symbols<'a>(BTreeMap<&'a str, BTreeMap<(&'a str, u32), Vec<&'a Node>>>);
impl<'a> Symbols<'a> {
    pub(super) fn new(f: &'a GraphFile) -> Self {
        let mut map = BTreeMap::<&'a str, BTreeMap<(&'a str, u32), Vec<&'a Node>>>::new();
        for n in &f.nodes {
            if matches!(n.kind.as_str(), "class" | "interface" | "method" | "field") {
                map.entry(&n.qualified_name)
                    .or_default()
                    .entry((&n.kind, n.end_line))
                    .or_default()
                    .push(n);
            }
        }
        Self(map)
    }
    pub(super) fn at(&self, k: &str, q: &str, n: Ast) -> Option<&'a Node> {
        let start = n.start_position().row as u32 + 1;
        let end = n.end_position().row as u32 + 1;
        let mut hits = self
            .0
            .get(q)?
            .get(&(k, end))?
            .iter()
            .copied()
            .filter(|s| s.start_line >= start);
        let hit = hits.next()?;
        hits.next().is_none().then_some(hit)
    }
}
fn bad_shadow(n: Ast<'_>, s: &str, shadows: &mut BTreeSet<String>) -> bool {
    match n.kind() {
        "formal_parameter"
        | "spread_parameter"
        | "catch_formal_parameter"
        | "variable_declarator"
        | "enhanced_for_statement"
        | "resource"
        | "type_pattern" => match name(n, s) {
            Some(id) => {
                shadows.insert(id.into());
            }
            None => return true,
        },
        "record_pattern" | "record_pattern_component" => return true,
        _ => (),
    }
    false
}
fn uses(
    body: Ast<'_>,
    params: Ast<'_>,
    s: &str,
    fields: &BTreeMap<&str, String>,
    caller: &str,
    out: &mut Java,
) {
    let mut shadows = BTreeSet::new();
    let mut calls = Vec::new();
    let mut stack = vec![params, body];
    while let Some(n) = stack.pop() {
        if matches!(
            n.kind(),
            "class_body"
                | "lambda_expression"
                | "class_declaration"
                | "interface_declaration"
                | "anonymous_class_body"
        ) {
            continue;
        }
        if bad_shadow(n, s, &mut shadows) {
            return;
        }
        if n.kind() == "method_invocation"
            && n.child_by_field_name("arguments")
                .is_some_and(|x| kids(x).next().is_none())
        {
            if let (Some(obj), Some(m)) = (n.child_by_field_name("object"), name(n, s)) {
                let field = match obj.kind() {
                    "identifier" => Some((text(obj, s), false)),
                    "field_access"
                        if obj
                            .child_by_field_name("object")
                            .is_some_and(|x| x.kind() == "this") =>
                    {
                        obj.child_by_field_name("field").map(|x| (text(x, s), true))
                    }
                    _ => None,
                };
                if let Some((id, explicit)) = field {
                    let (l, c) = point(n, s);
                    calls.push((id, explicit, m, l, c));
                }
            }
        }
        stack.extend(kids(n));
    }
    for (field, explicit, method, l, c) in calls {
        if let Some(fq) = fields
            .get(field)
            .filter(|_| explicit || !shadows.contains(field))
        {
            out.calls
                .push((caller.into(), fq.clone(), method.into(), l, c));
        }
    }
}
pub(super) fn scan(f: &GraphFile, src: &str, root: Ast, symbols: &Symbols) -> Java {
    let mut out = Java::default();
    let Some(u) = Unit::new(root, src) else {
        return out;
    };
    // A type declaration nearer than an explicit source import can shadow it.
    // Without a Java symbol table, a file-wide veto is preferable to a wrong edge.
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if matches!(
            n.kind(),
            "class_declaration"
                | "interface_declaration"
                | "enum_declaration"
                | "record_declaration"
                | "annotation_type_declaration"
                | "type_parameter"
        ) {
            let ident = n
                .child_by_field_name("name")
                .or_else(|| kids(n).find(|k| k.kind() == "type_identifier"));
            if ident.is_some_and(|id| u.imports.contains_key(text(id, src))) {
                return out;
            }
        }
        stack.extend(kids(n));
    }
    let namespace = f
        .nodes
        .iter()
        .find(|n| n.kind == "namespace" && n.qualified_name == u.package);
    if let Some(ns) = namespace {
        for import in kids(root).filter(|n| n.kind() == "import_declaration") {
            if let Some(q) = kids(import).next() {
                let full = text(q, src);
                if u.imports.values().any(|v| *v == full) {
                    let (l, c) = point(import, src);
                    out.imports.push((ns.id.clone(), full.into(), l, c));
                }
            }
        }
    }
    for c in
        kids(root).filter(|n| matches!(n.kind(), "class_declaration" | "interface_declaration"))
    {
        let (Some(cls), Some(body)) = (name(c, src), c.child_by_field_name("body")) else {
            continue;
        };
        let rawkind = if c.kind() == "interface_declaration" {
            "interface"
        } else {
            "class"
        };
        let qualified = format!("{}::{cls}", u.package);
        let Some(symbol) = symbols.at(rawkind, &qualified, c) else {
            continue;
        };
        let mut ty = Type {
            fq: format!("{}.{}", u.package, cls),
            id: symbol.id.clone(),
            kind: rawkind.into(),
            exposed: has(c, "public") && c.child_by_field_name("type_parameters").is_none(),
            methods: BTreeMap::new(),
            implements: vec![],
        };
        if let Some(interfaces) = c.child_by_field_name("interfaces") {
            if let Some(list) = kids(interfaces).find(|n| n.kind() == "type_list") {
                ty.implements
                    .extend(kids(list).filter_map(|t| u.resolve(t)))
            }
        }
        let mut fields = BTreeMap::new();
        let mut config_names = BTreeSet::new();
        for field in kids(body).filter(|n| n.kind() == "field_declaration") {
            let declarators: Vec<_> = kids(field)
                .filter(|d| d.kind() == "variable_declarator")
                .collect();
            let [decl] = declarators.as_slice() else {
                continue;
            };
            let Some(id) = name(*decl, src) else { continue };
            if !has(field, "static") && crate::resolution::ident(id) {
                config_names.insert(id);
            }
            for a in annotations(field) {
                match ann_name(a, &u).as_deref() {
                    Some("org.springframework.beans.factory.annotation.Value") => {
                        if let Some(k) = arg(a, &u, &["value"]).and_then(placeholder) {
                            out.config.push(config(
                                f,
                                a,
                                src,
                                k,
                                BTreeSet::from([k.into()]),
                                false,
                            ));
                        }
                    }
                    Some(
                        "javax.annotation.Resource"
                        | "jakarta.annotation.Resource"
                        | "org.springframework.beans.factory.annotation.Autowired",
                    ) if !has(field, "static") => {
                        if let Some(target) =
                            field.child_by_field_name("type").and_then(|t| u.resolve(t))
                        {
                            if let Some(node) =
                                symbols.at("field", &format!("{qualified}::{id}"), field)
                            {
                                let (l, c) = point(*decl, src);
                                out.fields.push((node.id.clone(), target.clone(), l, c));
                            }
                            fields.insert(id, target);
                        }
                    }
                    _ => (),
                }
            }
        }
        for a in annotations(c) {
            if ann_name(a, &u).as_deref()
                == Some("org.springframework.boot.context.properties.ConfigurationProperties")
            {
                if let Some(prefix) =
                    arg(a, &u, &["prefix", "value"]).filter(|p| key(p) && canonical(p))
                {
                    out.config.push(config(
                        f,
                        a,
                        src,
                        prefix,
                        config_names
                            .iter()
                            .map(|name| format!("{prefix}.{name}"))
                            .collect(),
                        true,
                    ));
                }
            }
        }
        for m in kids(body).filter(|n| n.kind() == "method_declaration") {
            let (Some(n), Some(par)) = (name(m, src), m.child_by_field_name("parameters")) else {
                continue;
            };
            let Some(sym) = symbols.at("method", &format!("{qualified}::{n}"), m) else {
                continue;
            };
            let without_body = m.child_by_field_name("body").is_none();
            let (l, c) = point(m, src);
            let public = (has(m, "public") || (rawkind == "interface" && !has(m, "private")))
                && !has(m, "static");
            ty.methods.entry(n.into()).or_default().push(Member {
                id: sym.id.clone(),
                line: l,
                col: c,
                public,
                noargs: kids(par).next().is_none()
                    && m.child_by_field_name("type_parameters").is_none(),
                abstract_: without_body,
                sql_override: annotations(m).filter_map(|a| ann_name(a, &u)).any(|a| {
                    matches!(
                        a.strip_prefix("org.apache.ibatis.annotations."),
                        Some(
                            "Select"
                                | "Insert"
                                | "Update"
                                | "Delete"
                                | "SelectProvider"
                                | "InsertProvider"
                                | "UpdateProvider"
                                | "DeleteProvider"
                        )
                    )
                }),
                returns: m.child_by_field_name("type").and_then(|n| match n.kind() {
                    "void_type" | "integral_type" | "floating_point_type" | "boolean_type" => {
                        Some(text(n, src).into())
                    }
                    _ => u.resolve(n),
                }),
            });
            if !fields.is_empty() {
                if let Some(b) = m.child_by_field_name("body") {
                    uses(b, par, src, &fields, &sym.id, &mut out);
                }
            }
        }
        out.types.push(ty);
    }
    out
}
