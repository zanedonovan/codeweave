use super::*;
fn ident(s: &str) -> bool {
    let mut b = s.bytes();
    b.next()
        .is_some_and(|x| x.is_ascii_alphabetic() || x == b'_')
        && b.all(|x| x.is_ascii_alphanumeric() || x == b'_')
}
fn path(s: &str) -> bool {
    s.len() <= 1024 && s.split('\\').all(ident)
}
pub(super) struct Names {
    ns: String,
    aliases: BTreeMap<String, String>,
    imports: BTreeMap<usize, String>,
}
impl Names {
    pub fn of(root: Node, s: &str) -> Option<Self> {
        let mut ns = None;
        let mut aliases = BTreeMap::new();
        let mut imports = BTreeMap::new();
        let mut declared = BTreeSet::new();
        for n in children(root) {
            match n.kind() {
                "php_tag" => (),
                "namespace_definition"
                    if ns.is_none()
                        && aliases.is_empty()
                        && declared.is_empty()
                        && n.child_by_field_name("body").is_none() =>
                {
                    let q = atom(n, "name", s)?;
                    if !path(q) {
                        return None;
                    }
                    ns = Some(q.to_owned())
                }
                "namespace_use_declaration"
                    if declared.is_empty() && n.child_by_field_name("type").is_none() =>
                {
                    let c = exact_one(children(n))?;
                    if c.kind() != "namespace_use_clause" || c.child_by_field_name("type").is_some()
                    {
                        return None;
                    }
                    let source = children(c).next()?;
                    if !matches!(source.kind(), "qualified_name" | "name") {
                        return None;
                    }
                    let q = text(source, s).trim_start_matches('\\');
                    if !path(q) {
                        return None;
                    }
                    let alias = atom(c, "alias", s).or_else(|| q.rsplit('\\').next())?;
                    if !ident(alias) || aliases.insert(key(alias), key(q)).is_some() {
                        return None;
                    }
                    imports.insert(n.start_byte(), q.to_owned());
                }
                "class_declaration"
                | "interface_declaration"
                | "trait_declaration"
                | "enum_declaration" => {
                    let q = key(atom(n, "name", s)?);
                    if !declared.insert(q.clone()) || aliases.contains_key(&q) {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        Some(Self {
            ns: ns.unwrap_or_default(),
            aliases,
            imports,
        })
    }
    fn resolve(&self, s: &str) -> Option<String> {
        let t = s.strip_prefix('\\').unwrap_or(s);
        if !path(t) || matches!(key(t).as_str(), "self" | "static" | "parent") {
            return None;
        }
        if s.starts_with('\\') {
            return Some(key(t));
        }
        let mut parts = t.splitn(2, '\\');
        let head = parts.next()?;
        if let Some(q) = self.aliases.get(&key(head)) {
            return Some(
                parts
                    .next()
                    .map_or_else(|| q.clone(), |tail| qualified(q, tail)),
            );
        }
        Some(qualified(&self.ns, t))
    }
    fn typed(&self, n: Node, s: &str) -> Option<String> {
        (n.kind() == "named_type").then_some(())?;
        let leaf = exact_one(children(n))?;
        matches!(leaf.kind(), "name" | "qualified_name").then_some(())?;
        self.resolve(text(leaf, s))
    }
}
pub(super) struct Fields(BTreeMap<String, Option<String>>, Option<String>);
impl Fields {
    fn add(&mut self, prop: &str, ty: Option<String>) {
        self.0
            .entry(prop.to_owned())
            .and_modify(|p| *p = None)
            .or_insert(ty);
    }
}
fn allowed_member(n: Node, s: &str, interface: bool) -> bool {
    children(n).all(|c| {
        matches!(
            c.kind(),
            "name" | "formal_parameters" | "compound_statement" | "primitive_type" | "named_type"
        ) || c.kind() == "visibility_modifier" && text(c, s).eq_ignore_ascii_case("public")
    }) && n
        .child_by_field_name("parameters")
        .is_some_and(|p| children(p).next().is_none())
        && n.child_by_field_name("body").is_some() != interface
}
// A private untyped property can have an observed assignment candidate without
// having a declared type. Limit this separate proof to a closed, tiny class
// where every method body is either that direct assignment from its own typed
// input or a returned, no-argument call on a literal property of $this.
fn sole_private_assignment(n: Node, s: &str, names: &Names) -> Option<(String, String)> {
    let body = n.child_by_field_name("body")?;
    if body.named_child_count() > 32 || children(n).any(|x| x.kind() == "base_clause") {
        return None;
    }
    let mut prop = None;
    let mut assignment = None;
    for member in children(body) {
        if member.kind() == "property_declaration" {
            if prop.is_some()
                || !children(member)
                    .map(|x| x.kind())
                    .eq(["visibility_modifier", "property_element"])
            {
                return None;
            }
            let mut cs = children(member);
            if !text(cs.next()?, s).eq_ignore_ascii_case("private") {
                return None;
            }
            let elem = cs.next()?;
            if elem.child_by_field_name("default_value").is_some() {
                return None;
            }
            prop = Some(atom(elem, "name", s)?);
            continue;
        }
        if member.kind() != "method_declaration"
            || children(member).any(|x| {
                !matches!(
                    x.kind(),
                    "visibility_modifier" | "name" | "formal_parameters" | "compound_statement"
                )
            })
        {
            return None;
        }
        let stmt = exact_one(children(member.child_by_field_name("body")?))?;
        let expr = exact_one(children(stmt))?;
        let write = stmt.kind() == "expression_statement" && expr.kind() == "assignment_expression";
        let access = if write {
            expr.child_by_field_name("left")?
        } else {
            if stmt.kind() != "return_statement"
                || expr.kind() != "member_call_expression"
                || expr.child_by_field_name("name")?.kind() != "name"
                || children(expr.child_by_field_name("arguments")?)
                    .next()
                    .is_some()
            {
                return None;
            }
            expr.child_by_field_name("object")?
        };
        if access.kind() != "member_access_expression"
            || simple_var(access.child_by_field_name("object")?, s) != Some("$this")
            || access.child_by_field_name("name")?.kind() != "name"
        {
            return None;
        }
        if write {
            let var = simple_var(expr.child_by_field_name("right")?, s)?;
            let mut input = None;
            for param in children(member.child_by_field_name("parameters")?) {
                if param.kind() != "simple_parameter"
                    || children(param).any(|x| !matches!(x.kind(), "named_type" | "variable_name"))
                {
                    return None;
                }
                if atom(param, "name", s) == Some(var) {
                    if input.is_some() {
                        return None;
                    };
                    input = names.typed(param.child_by_field_name("type")?, s)
                }
            }
            let pair = (format!("${}", atom(access, "name", s)?), input?);
            if assignment.replace(pair).is_some() {
                return None;
            }
        }
    }
    let (name, ty) = assignment?;
    (Some(name.as_str()) == prop).then_some((name, ty))
}
pub(super) fn declaration(
    n: Node,
    s: &str,
    names: &Names,
    sites: &Sites,
    p: &str,
) -> Option<(String, Decl, Fields)> {
    let q = qualified(&names.ns, atom(n, "name", s)?);
    if children(n).any(|c| {
        !matches!(
            c.kind(),
            "name" | "declaration_list" | "base_clause" | "final_modifier" | "readonly_modifier"
        )
    }) {
        return None;
    }
    let mut parent = None;
    let mut methods = BTreeMap::new();
    let mut fields = Fields(BTreeMap::new(), None);
    for c in children(n).filter(|c| c.kind() == "base_clause") {
        parent = Some(names.resolve(text(exact_one(children(c))?, s))?)
    }
    let is_iface = n.kind() == "interface_declaration";
    for m in children(n.child_by_field_name("body")?) {
        match m.kind() {
            "property_declaration" => {
                let simple = children(m).all(|x| {
                    matches!(
                        x.kind(),
                        "property_element"
                            | "visibility_modifier"
                            | "readonly_modifier"
                            | "named_type"
                    )
                });
                for e in children(m).filter(|x| x.kind() == "property_element") {
                    let prop = atom(e, "name", s)?;
                    let ty = simple
                        .then(|| names.typed(m.child_by_field_name("type")?, s))
                        .flatten();
                    fields.add(prop, ty);
                }
            }
            "method_declaration" => {
                let name = key(atom(m, "name", s)?);
                if name.starts_with("__") && name != "__construct" {
                    return None;
                }
                let dest = allowed_member(m, s, is_iface)
                    .then(|| sites.id(m, s).map(str::to_owned))
                    .flatten();
                if methods.insert(name.clone(), dest).is_some() {
                    return None;
                }
                if name == "__construct" {
                    for param in children(m.child_by_field_name("parameters")?)
                        .filter(|p| p.kind() == "property_promotion_parameter")
                    {
                        let prop = atom(param, "name", s)?;
                        let ok = children(param).all(|x| {
                            matches!(
                                x.kind(),
                                "visibility_modifier"
                                    | "readonly_modifier"
                                    | "named_type"
                                    | "variable_name"
                            )
                        });
                        fields.add(
                            prop,
                            ok.then(|| names.typed(param.child_by_field_name("type")?, s))
                                .flatten(),
                        );
                    }
                }
            }
            _ => return None,
        }
    }
    if let Some((name, ty)) = sole_private_assignment(n, s, names) {
        if let Some(entry) = fields.0.get_mut(&name) {
            *entry = Some(ty);
            fields.1 = Some(name)
        }
    }
    Some((
        q,
        Decl {
            path: p.into(),
            id: sites.id(n, s)?.into(),
            new_without_args: !is_iface
                && parent.is_none()
                && (!methods.contains_key("__construct")
                    || methods.get("__construct").is_some_and(Option::is_some)),
            parent,
            methods,
        },
        fields,
    ))
}
fn simple_var<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    (n.kind() == "variable_name" && exact_one(children(n))?.kind() == "name").then(|| text(n, s))
}
fn local_ty(n: Node, caller: Node, var: &str, s: &str, names: &Names) -> Option<(String, bool)> {
    let params = caller.child_by_field_name("parameters")?;
    if params.named_child_count() > 32
        || caller.child_by_field_name("body")?.named_child_count() > 64
    {
        return None;
    }
    let mut binds = Vec::new();
    for p in children(params) {
        if p.kind() != "simple_parameter" || p.child_by_field_name("reference_modifier").is_some() {
            return None;
        }
        if atom(p, "name", s) == Some(var) {
            binds.push((names.typed(p.child_by_field_name("type")?, s)?, false))
        }
    }
    // No intervening flow, variable aliases or nested scopes. A later assignment
    // cannot certify an earlier call. A second assignment vetoes the profile.
    for stmt in children(caller.child_by_field_name("body")?) {
        if !matches!(stmt.kind(), "return_statement" | "expression_statement") {
            return None;
        }
        let x = exact_one(children(stmt))?;
        match x.kind() {
            "assignment_expression" => {
                let lhs = simple_var(x.child_by_field_name("left")?, s)?;
                let rhs = x.child_by_field_name("right")?;
                if lhs != var
                    || x.end_byte() > n.start_byte()
                    || rhs.kind() != "object_creation_expression"
                {
                    return None;
                }
                let mut parts = children(rhs);
                let ty = parts.next()?;
                let args = parts.next()?;
                if ty.kind() != "name"
                    || args.kind() != "arguments"
                    || children(args).next().is_some()
                    || parts.next().is_some()
                {
                    return None;
                }
                binds.push((names.resolve(text(ty, s))?, true));
            }
            "member_call_expression"
                if x.child_by_field_name("arguments")
                    .is_some_and(|a| children(a).next().is_none()) =>
            {
                ()
            }
            _ => return None,
        }
    }
    (binds.len() == 1).then(|| binds.remove(0))
}
pub(super) fn caller(
    n: Node,
    r: &Reference,
    s: &str,
    sites: &Sites,
    names: &Names,
    owners: &BTreeMap<usize, (String, Fields)>,
    p: &str,
) -> Option<Call> {
    let caller = method(n, "method_declaration")?;
    if sites.id(caller, s)? != r.from_node_id
        || children(caller).any(|x| matches!(x.kind(), "static_modifier" | "attribute_list"))
    {
        return None;
    }
    let class = caller.parent()?.parent()?;
    let (q, fields) = owners.get(&class.id())?;
    let method = n.child_by_field_name("name")?;
    let recv = n.child_by_field_name("object")?;
    if method.kind() != "name"
        || children(n.child_by_field_name("arguments")?)
            .next()
            .is_some()
    {
        return None;
    }
    let spelling = text(method, s);
    let mut basis = "php-declared-receiver-member";
    let (ty, requires_new) = if recv.kind() == "member_access_expression" {
        if simple_var(recv.child_by_field_name("object")?, s) != (Some("$this")) {
            return None;
        }
        let name = recv.child_by_field_name("name")?;
        if name.kind() != "name" {
            return None;
        }
        let prop = text(name, s);
        if r.reference_name != format!("this->{prop}.{spelling}") {
            return None;
        }
        let var = format!("${prop}");
        if fields.1.as_deref() == Some(&var) {
            basis = "php-private-property-assigned-from-typed-input"
        }
        (fields.0.get(&var)?.as_ref()?.clone(), false)
    } else {
        let var = simple_var(recv, s)?;
        if var == "$this" || r.reference_name != format!("{}.{spelling}", var.strip_prefix('$')?) {
            return None;
        }
        local_ty(n, caller, var, s, names)?
    };
    Some(Call {
        path: p.into(),
        owner: q.clone(),
        ty,
        member: key(spelling),
        site: r.clone(),
        requires_new,
        basis,
    })
}
pub(super) fn type_at(
    root: Node,
    offset: usize,
    r: &Reference,
    s: &str,
    names: &Names,
) -> Option<String> {
    if r.reference_kind == "imports" {
        let q = names.imports.get(&offset)?;
        return (r.reference_name == *q).then(|| key(q));
    }
    let mut n = root.descendant_for_byte_range(offset, offset + 1)?;
    while n.start_byte() == offset {
        if n.kind() == "named_type" {
            let owner = n.parent()?;
            if !matches!(
                owner.kind(),
                "method_declaration"
                    | "simple_parameter"
                    | "property_promotion_parameter"
                    | "property_declaration"
            ) {
                return None;
            }
            if !(r.reference_name == text(n, s)
                || text(n, s).rsplit('\\').next() == Some(&r.reference_name))
            {
                return None;
            }
            return names.typed(n, s);
        }
        n = n.parent()?;
    }
    None
}
pub(super) fn anchored_includes(batch: &mut Batch, f: &GraphFile, s: &str, root: Node, id: &str) {
    for stmt in children(root).filter(|n| n.kind() == "expression_statement") {
        let Some(inc) = exact_one(children(stmt)) else {
            continue;
        };
        if !matches!(
            inc.kind(),
            "include_expression"
                | "include_once_expression"
                | "require_expression"
                | "require_once_expression"
        ) {
            continue;
        }
        let Some(mut arg) = exact_one(children(inc)) else {
            continue;
        };
        if arg.kind() == "parenthesized_expression" {
            let Some(inner) = exact_one(children(arg)) else {
                continue;
            };
            arg = inner;
        }
        let Some(left) = arg.child_by_field_name("left") else {
            continue;
        };
        let Some(right) = arg.child_by_field_name("right") else {
            continue;
        };
        if arg.kind() != "binary_expression"
            || atom(arg, "operator", s) != Some(".")
            || left.kind() != "name"
            || !text(left, s).eq_ignore_ascii_case("__DIR__")
            || !matches!(right.kind(), "string" | "encapsed_string")
        {
            continue;
        }
        let Some(value) = exact_one(children(right)).filter(|n| n.kind() == "string_content")
        else {
            continue;
        };
        let Some(tail) = text(value, s).strip_prefix('/') else {
            continue;
        };
        if !is_php_include_path_ref("php", "imports", tail)
            || tail.len() > 512
            || tail.split('/').any(|p| {
                p.is_empty()
                    || p.starts_with('.')
                    || !p
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
            })
        {
            continue;
        }
        let dest = f
            .path
            .rsplit_once('/')
            .map_or_else(|| tail.into(), |(dir, _)| format!("{dir}/{tail}"));
        let pos = inc.start_position();
        let col = s[inc.start_byte() - pos.column..inc.start_byte()]
            .encode_utf16()
            .count() as u32;
        batch.includes.push((
            f.path.clone(),
            dest,
            Edge {
                source: id.into(),
                target: String::new(),
                kind: "imports".into(),
                line: Some(pos.row as u32 + 1),
                column: Some(col),
                provenance: "heuristic".into(),
                metadata: serde_json::json!({"basis":"php-dir-literal","runtimeVerified":false}),
            },
        ));
    }
}
