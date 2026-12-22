//! PHP AST evidence. No evaluation, autoload execution, directory search or bare-name fallback.
use super::*;
use tree_sitter::{Node, Parser};
fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn field<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    n.child_by_field_name(k)
}
fn only(n: Node<'_>) -> Option<Node<'_>> {
    let mut ch = children(n);
    let a = ch.next()?;
    ch.next().is_none().then_some(a)
}
fn name<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    Some(&s[field(n, "name")?.byte_range()])
}
pub(super) fn valid(n: &str) -> bool {
    !n.is_empty() && n.split('\\').all(crate::resolution::ident)
}
struct Unit<'s> {
    s: &'s str,
    ns: &'s str,
    imports: BTreeMap<String, &'s str>,
    shadow: bool,
}
fn namespace<'s>(root: Node, s: &'s str) -> Option<&'s str> {
    let mut nss = children(root).filter(|n| n.kind() == "namespace_definition");
    let ns = nss.next()?;
    if nss.next().is_some() || field(ns, "body").is_some() {
        return None;
    }
    let ns = name(ns, s)?;
    if !valid(ns) {
        return None;
    }
    Some(ns)
}
impl<'s> Unit<'s> {
    fn parse(root: Node, s: &'s str) -> Option<Self> {
        let ns = namespace(root, s)?;
        let mut u = Self {
            s,
            ns,
            imports: BTreeMap::new(),
            shadow: false,
        };
        for n in children(root).filter(|n| n.kind() == "namespace_use_declaration") {
            if field(n, "body").is_some() {
                return None;
            } // Grouped import; don't silently mis-bind it.
            for c in children(n).filter(|n| n.kind() == "namespace_use_clause") {
                let target = children(c).find(|n| matches!(n.kind(), "qualified_name" | "name"))?;
                let full = s[target.byte_range()].trim_start_matches('\\');
                if !valid(full) {
                    return None;
                }
                let short = field(c, "alias")
                    .map(|n| &s[n.byte_range()])
                    .or_else(|| full.rsplit('\\').next())?;
                let flavor = field(c, "type")
                    .or_else(|| field(n, "type"))
                    .map(|n| &s[n.byte_range()]);
                match flavor.map(str::to_ascii_lowercase).as_deref() {
                    Some("function") => {
                        if short.eq_ignore_ascii_case("event") {
                            u.shadow = true;
                        }
                    }
                    Some("const") => (),
                    None => {
                        if u.imports
                            .insert(key(short), full)
                            .is_some_and(|old| !old.eq_ignore_ascii_case(full))
                        {
                            return None;
                        }
                    }
                    _ => return None,
                }
            }
        }
        Some(u)
    }
    fn resolve(&self, n: Node) -> Option<String> {
        if !matches!(n.kind(), "name" | "qualified_name") {
            return None;
        }
        let text = &self.s[n.byte_range()];
        let full = text.strip_prefix('\\').unwrap_or(text);
        if !valid(full) {
            return None;
        }
        if text.starts_with('\\') {
            return Some(full.into());
        }
        let (head, rest) = full.split_once('\\').unwrap_or((full, ""));
        if matches!(
            key(head).as_str(),
            "self" | "parent" | "static" | "namespace"
        ) {
            return None;
        }
        if let Some(&v) = self.imports.get(&key(head)) {
            return Some(if rest.is_empty() {
                v.into()
            } else {
                format!("{v}\\{rest}")
            });
        }
        Some(format!("{}\\{full}", self.ns))
    }
    fn event_types(&self, n: Node) -> Option<BTreeSet<String>> {
        let params = field(n, "parameters")?;
        let p = only(params)?;
        if p.kind() != "simple_parameter" {
            return None;
        }
        let t = field(p, "type")?;
        let mut atoms = vec![t];
        if t.kind() == "union_type" {
            atoms = children(t).collect()
        }
        atoms
            .into_iter()
            .map(|n| {
                let v = if n.kind() == "named_type" {
                    only(n)?
                } else {
                    return None;
                };
                Some(key(&self.resolve(v)?))
            })
            .collect()
    }
    fn mapped_type(&self, n: Node) -> Option<String> {
        if n.kind() != "class_constant_access_expression" {
            return None;
        }
        let mut ch = children(n);
        let owner = ch.next()?;
        let tag = ch.next()?;
        if !self.s[tag.byte_range()].eq_ignore_ascii_case("class") || ch.next().is_some() {
            return None;
        }
        Some(key(&self.resolve(owner)?))
    }
}
pub(super) fn scan(p: &mut Project, file: &GraphFile, rel: &str, src: &str) {
    let mut parser = Parser::new();
    let Some(tree) = cg_kernel::grammar_for("php")
        .and_then(|g| parser.set_language(&g).ok())
        .and_then(|_| parser.parse(src, None))
    else {
        return;
    };
    if tree.root_node().has_error() {
        return;
    }
    // The local parser can prove that certain declarations cannot construct an event.
    // Count such identities even when we decline binding this unit's import syntax.
    if let Some(ns) = namespace(tree.root_node(), src) {
        for c in children(tree.root_node()).filter(|n| {
            matches!(
                n.kind(),
                "class_declaration"
                    | "interface_declaration"
                    | "trait_declaration"
                    | "enum_declaration"
            )
        }) {
            let no_instance = c.kind() != "class_declaration"
                || children(c).any(|n| n.kind() == "abstract_modifier")
                || field(c, "body").into_iter().flat_map(children).any(|m| {
                    m.kind() == "method_declaration"
                        && name(m, src).is_some_and(|s| s.eq_ignore_ascii_case("__construct"))
                        && children(m).any(|v| {
                            v.kind() == "visibility_modifier"
                                && !src[v.byte_range()].eq_ignore_ascii_case("public")
                        })
                });
            if no_instance {
                if let Some(c) = name(c, src) {
                    p.nonconstructible.insert(key(&format!("{ns}\\{c}")));
                }
            }
        }
    }
    let Some(u) = Unit::parse(tree.root_node(), src) else {
        return;
    };
    let methods: BTreeMap<_, _> = file
        .nodes
        .iter()
        .filter(|n| n.kind == "method")
        .map(|n| {
            (
                (n.qualified_name.as_str(), n.start_line, n.end_line),
                n.id.as_str(),
            )
        })
        .collect();
    for cls in children(tree.root_node()).filter(|n| n.kind() == "class_declaration") {
        let (Some(c), Some(body)) = (name(cls, src), field(cls, "body")) else {
            continue;
        };
        let owner = key(&format!("{}\\{c}", u.ns));
        let base = children(cls).find(|n| n.kind() == "base_clause");
        let known_base = base
            .and_then(only)
            .and_then(|n| u.resolve(n))
            .is_some_and(|n| {
                n.eq_ignore_ascii_case(
                    "Illuminate\\Foundation\\Support\\Providers\\EventServiceProvider",
                )
            });
        let conventional_provider = owner == "app\\providers\\eventserviceprovider"
            && rel == "Providers/EventServiceProvider.php";
        let provider = known_base || base.is_none() && conventional_provider;
        if provider {
            for prop in children(body).filter(|n| n.kind() == "property_declaration") {
                provider_map(p, &u, file, &owner, prop)
            }
        }
        for m in children(body).filter(|n| n.kind() == "method_declaration") {
            let Some(name) = name(m, src) else { continue };
            let q = format!("{}::{c}::{name}", u.ns);
            let Some(id) = methods.get(&(
                q.as_str(),
                m.start_position().row as u32 + 1,
                m.end_position().row as u32 + 1,
            )) else {
                continue;
            };
            let member = Member {
                owner: owner.clone(),
                id: (*id).into(),
                path: file.path.clone(),
            };
            let accessible = !children(m).any(|n| {
                matches!(n.kind(), "static_modifier" | "abstract_modifier")
                    || n.kind() == "visibility_modifier"
                        && !src[n.byte_range()].eq_ignore_ascii_case("public")
            });
            if name.eq_ignore_ascii_case("handle")
                && accessible
                && !p.nonconstructible.contains(&owner)
                && field(m, "body").is_some()
            {
                let types = u.event_types(m);
                let untyped = field(m, "parameters").is_some_and(|ps| {
                    children(ps).next().is_none()
                        || only(ps).is_some_and(|t| {
                            t.kind() == "simple_parameter" && field(t, "type").is_none()
                        })
                });
                if types.is_some() || untyped {
                    p.handlers.entry(owner.clone()).or_default().push(Handler {
                        member: member.clone(),
                        auto: rel.starts_with("Listeners/")
                            && owner.starts_with("app\\listeners\\"),
                        types: types.unwrap_or_default(),
                        untyped,
                    });
                }
            }
            if let Some(body) = field(m, "body") {
                publications(p, &u, &member, body);
            }
        }
    }
}
fn provider_map(p: &mut Project, u: &Unit, file: &GraphFile, owner: &str, n: Node) {
    if children(n).any(|n| n.kind() == "static_modifier") {
        return;
    }
    for v in
        children(n).filter(|n| n.kind() == "property_element" && name(*n, u.s) == Some("$listen"))
    {
        let Some(arr) =
            field(v, "default_value").filter(|n| n.kind() == "array_creation_expression")
        else {
            continue;
        };
        let mut pairs = BTreeMap::new();
        for item in children(arr) {
            let mut parts = children(item);
            let Some(event) = parts.next().and_then(|e| u.mapped_type(e)) else {
                return;
            };
            let Some(arr) = parts
                .next()
                .filter(|n| n.kind() == "array_creation_expression")
            else {
                return;
            };
            if parts.next().is_some() {
                return;
            }
            let listeners: Option<Vec<_>> = children(arr)
                .map(|item| u.mapped_type(only(item)?))
                .collect();
            let Some(listeners) = listeners else { return };
            if pairs.insert(event, listeners).is_some() {
                return;
            } // duplicate PHP keys overwrite; no invented merge
        }
        for (event, ls) in pairs {
            for listener in ls {
                p.maps.push(Registration {
                    owner: owner.into(),
                    file: file.path.clone(),
                    event: event.clone(),
                    listener,
                });
            }
        }
    }
}
fn publications(p: &mut Project, u: &Unit, member: &Member, body: Node) {
    let mut stack = vec![body];
    while let Some(n) = stack.pop() {
        if matches!(
            n.kind(),
            "anonymous_function"
                | "arrow_function"
                | "function_definition"
                | "anonymous_class"
                | "class_declaration"
        ) {
            continue;
        }
        stack.extend(children(n));
        if n.kind() != "function_call_expression" {
            continue;
        }
        let Some(f) =
            field(n, "function").filter(|n| matches!(n.kind(), "name" | "qualified_name"))
        else {
            continue;
        };
        let f = &u.s[f.byte_range()];
        let global = f.eq_ignore_ascii_case("\\event");
        if !(global || f.eq_ignore_ascii_case("event") && !u.shadow) {
            continue;
        }
        let Some(arg) = field(n, "arguments")
            .and_then(only)
            .filter(|n| n.kind() == "argument" && field(*n, "name").is_none())
            .and_then(only)
            .filter(|n| n.kind() == "object_creation_expression")
        else {
            continue;
        };
        let mut ch = children(arg);
        let Some(event) = ch.next().and_then(|t| u.resolve(t)) else {
            continue;
        };
        if ch.next().is_some_and(|n| n.kind() != "arguments") || ch.next().is_some() {
            continue;
        }
        let pt = n.start_position();
        let col = u.s[n.start_byte() - pt.column..n.start_byte()]
            .encode_utf16()
            .count() as u32;
        p.publishers.push(Publish {
            member: member.clone(),
            event,
            namespace: key(u.ns),
            global,
            line: pt.row as u32 + 1,
            col,
        });
    }
}
