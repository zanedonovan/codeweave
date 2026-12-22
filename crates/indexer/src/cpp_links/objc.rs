//! ObjC selector identity is (declared class, class/instance method, *entire*
//! selector). No suffix matching, framework SDK discovery or runtime calls.
mod chains;
use super::{emit, BTreeMap, BTreeSet, Edge, GraphFile};
use std::path::Path;
use tree_sitter::{Node, Parser};
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct Selector {
    class_method: bool,
    name: String,
}
struct Interface {
    name: String,
    id: String,
    declarations: BTreeSet<Selector>,
}
struct Implementation {
    owner: String,
    methods: Vec<(Selector, String)>,
}
struct Site {
    caller: String,
    owner: String,
    key: Selector,
    class_receiver: bool,
    at: (u32, u32),
    receiver_at: (u32, u32),
}
#[derive(Default)]
struct Unit {
    file: String,
    factory_sites: Vec<chains::Candidate>,
    includes: Vec<(String, (u32, u32))>,
    externals: Vec<(String, (u32, u32))>,
    interfaces: Vec<Interface>,
    impls: Vec<Implementation>,
    sites: Vec<Site>,
}
#[derive(Default)]
pub(super) struct Messages {
    class_paths: BTreeMap<String, BTreeSet<String>>,
    units: BTreeMap<String, Unit>,
}
impl Messages {
    pub(super) fn scan(&mut self, g: &GraphFile, s: &str) {
        for n in &g.nodes {
            if n.kind == "class" {
                self.class_paths
                    .entry(n.name.clone())
                    .or_default()
                    .insert(g.path.clone());
            }
        }
        if let Some(u) = parse(g, s) {
            self.units.insert(g.path.clone(), u);
        }
    }
    pub(super) fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::new();
        let mut scopes = BTreeMap::new();
        for (p, u) in self
            .units
            .iter()
            .filter(|(p, _)| !covered.contains(p.as_str()))
        {
            let mut scope = BTreeSet::from([p.as_str()]);
            for (import, (line, col)) in &u.externals {
                // Declaration in THIS source, not a resolved filesystem/SDK dependency.
                emit(
                    &mut out,
                    p,
                    &u.file,
                    import,
                    ("imports", *line, *col),
                    serde_json::json!({"evidence":"objc-system-import-declaration"}),
                );
            }
            for (inc, (l, c)) in &u.includes {
                let Some(t) = self
                    .units
                    .get(inc)
                    .filter(|_| !covered.contains(inc.as_str()))
                else {
                    continue;
                };
                scope.insert(inc);
                emit(
                    &mut out,
                    p,
                    &u.file,
                    &t.file,
                    ("imports", *l, *c),
                    serde_json::json!({"evidence":"objc-quoted-import"}),
                );
            }
            scopes.insert(p.as_str(), scope);
        }
        let interface = |p: &str, c: &str| {
            let mut it = scopes
                .get(p)?
                .iter()
                .flat_map(|f| self.units[*f].interfaces.iter().map(move |d| (*f, d)))
                .filter(|(_, d)| d.name == c);
            let one = it.next()?;
            it.next().is_none().then_some(one)
        };
        let mut methods: BTreeMap<(&str, &str, &Selector), Vec<&str>> = BTreeMap::new();
        let mut owners: BTreeMap<(&str, &str), usize> = BTreeMap::new();
        for (p, u) in &self.units {
            for imp in &u.impls {
                let Some((decl, iface)) = interface(p, &imp.owner) else {
                    continue;
                };
                *owners.entry((decl, &iface.name)).or_default() += 1;
                for (sel, id) in &imp.methods {
                    methods
                        .entry((decl, &iface.name, sel))
                        .or_default()
                        .push(id);
                }
            }
        }
        for (p, u) in self
            .units
            .iter()
            .filter(|(p, _)| !covered.contains(p.as_str()))
        {
            for site in &u.factory_sites {
                if site.names.iter().all(|n| {
                    self.class_paths
                        .get(n)
                        .is_some_and(|paths| paths.len() == 1 && paths.contains(p))
                }) {
                    out.entry(p.clone()).or_default().push(site.edge.clone());
                }
            }
            for site in &u.sites {
                let Some((decl, iface)) = interface(p, &site.owner) else {
                    continue;
                };
                if site.class_receiver {
                    emit(
                        &mut out,
                        p,
                        &site.caller,
                        &iface.id,
                        ("references", site.receiver_at.0, site.receiver_at.1),
                        serde_json::json!({"evidence":"objc-class-receiver"}),
                    );
                }
                if !iface.declarations.contains(&site.key)
                    || owners.get(&(decl, &site.owner)) != Some(&1)
                {
                    continue;
                }
                let Some([id]) = methods
                    .get(&(decl, &site.owner, &site.key))
                    .map(Vec::as_slice)
                else {
                    continue;
                };
                emit(
                    &mut out,
                    p,
                    &site.caller,
                    id,
                    ("calls", site.at.0, site.at.1),
                    serde_json::json!({"evidence":"objc-typed-selector","selector":site.key.name,"classMethod":site.key.class_method}),
                );
            }
        }
        out
    }
}
fn kids(n: Node) -> impl Iterator<Item = Node> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn field<'a>(n: Node<'a>, f: &str) -> Option<Node<'a>> {
    n.child_by_field_name(f)
}
fn text<'a>(n: Node, s: &'a str) -> &'a str {
    &s[n.byte_range()]
}
fn point(n: Node, s: &str) -> (u32, u32) {
    (
        n.start_position().row as u32 + 1,
        s[..n.start_byte()]
            .rsplit('\n')
            .next()
            .unwrap_or("")
            .encode_utf16()
            .count() as u32,
    )
}
fn method(n: Node, s: &str) -> Option<Selector> {
    let class_method = match n.child(0)?.kind() {
        "+" => true,
        "-" => false,
        _ => return None,
    };
    let names: Vec<_> = kids(n)
        .filter(|k| k.kind() == "identifier")
        .map(|k| text(k, s))
        .collect();
    let arity = kids(n).filter(|k| k.kind() == "method_parameter").count();
    Some(Selector {
        class_method,
        name: selector_name(names, arity)?,
    })
}
fn selector_name(parts: Vec<&str>, arity: usize) -> Option<String> {
    if parts.is_empty() || (arity == 0 && parts.len() != 1) || (arity > 0 && arity != parts.len()) {
        return None;
    }
    Some(if arity == 0 {
        parts[0].to_owned()
    } else {
        format!("{}:", parts.join(":"))
    })
}
fn parse(g: &GraphFile, s: &str) -> Option<Unit> {
    let mut parser = Parser::new();
    parser.set_language(&cg_kernel::grammar_for("objc")?).ok()?;
    let t = parser.parse(s, None)?;
    if t.root_node().has_error() {
        return None;
    }
    let mut u = Unit {
        file: g.nodes.iter().find(|n| n.kind == "file")?.id.clone(),
        factory_sites: chains::proposals(g, t.root_node(), s),
        ..Unit::default()
    };
    for n in kids(t.root_node()) {
        if n.kind() == "preproc_include" {
            if !n.child(0).is_some_and(|k| text(k, s) == "#import") {
                continue;
            }
            if let Some(sys) = field(n, "path").filter(|h| h.kind() == "system_lib_string") {
                let Some(spelling) = text(sys, s)
                    .strip_prefix('<')
                    .and_then(|v| v.strip_suffix('>'))
                else {
                    continue;
                };
                let (line, col) = point(n, s);
                let mut imports = g.nodes.iter().filter(|v| {
                    v.kind == "import"
                        && v.name == spelling
                        && v.start_line == line
                        && v.start_column == col
                });
                if let Some(id) = imports
                    .next()
                    .map(|v| v.id.clone())
                    .filter(|_| imports.next().is_none())
                {
                    u.externals.push((id, (line, col)));
                }
                continue;
            }
            let Some(h) = field(n, "path").filter(|h| h.kind() == "string_literal") else {
                continue;
            };
            let mut parts = kids(h);
            let Some(path) = parts.next().filter(|x| x.kind() == "string_content") else {
                continue;
            };
            let path = text(path, s);
            if parts.next().is_some() || path.starts_with('/') || path.contains(['\\', ':', '\0']) {
                continue;
            }
            let Some(p) = crate::resolution::norm(&Path::new(&g.path).parent()?.join(path)) else {
                continue;
            };
            u.includes.push((p, point(n, s)));
            continue;
        }
        if !matches!(n.kind(), "class_interface" | "class_implementation") {
            continue;
        }
        if (0..n.child_count())
            .filter_map(|i| n.child(i))
            .any(|k| k.kind() == "(")
        {
            continue;
        } // category / extension
        let name = text(kids(n).find(|k| k.kind() == "identifier")?, s);
        if n.kind() == "class_interface" {
            let mut nodes = g
                .nodes
                .iter()
                .filter(|v| v.kind == "class" && v.name == name && v.start_line == point(n, s).0);
            let id = nodes.next()?.id.clone();
            if nodes.next().is_some() {
                continue;
            }
            u.interfaces.push(Interface {
                name: name.into(),
                id,
                declarations: kids(n)
                    .filter(|k| k.kind() == "method_declaration")
                    .filter_map(|k| method(k, s))
                    .collect(),
            });
        } else {
            let mut methods = vec![];
            for m in kids(n)
                .filter(|k| k.kind() == "implementation_definition")
                .flat_map(kids)
                .filter(|k| k.kind() == "method_definition")
            {
                let Some(sel) = method(m, s) else { continue };
                let (line, col) = point(m, s);
                let mut ids = g.nodes.iter().filter(|v| {
                    v.kind == "method"
                        && v.qualified_name == format!("{name}::{}", sel.name)
                        && v.start_line == line
                        && v.start_column == col
                });
                let Some(id) = ids.next().map(|n| n.id.clone()) else {
                    continue;
                };
                if ids.next().is_some() {
                    continue;
                }
                methods.push((sel.clone(), id.clone()));
                scan_body(&mut u, m, s, name, &sel, &id);
            }
            u.impls.push(Implementation {
                owner: name.into(),
                methods,
            });
        }
    }
    Some(u)
}
fn scan_body(u: &mut Unit, m: Node, s: &str, class: &str, method: &Selector, caller: &str) {
    let mut params = BTreeMap::new();
    let mut blocked = BTreeSet::new();
    for p in kids(m).filter(|x| x.kind() == "method_parameter") {
        let Some(id) = kids(p)
            .find(|x| x.kind() == "identifier")
            .map(|x| text(x, s))
        else {
            continue;
        };
        let ty = kids(p)
            .find(|x| x.kind() == "method_type")
            .and_then(|n| kids(n).find(|t| t.kind() == "type_name"))
            .and_then(|t| {
                let vs = kids(t).collect::<Vec<_>>();
                let [name, ptr] = vs.as_slice() else {
                    return None;
                };
                (name.kind() == "type_identifier"
                    && ptr.kind() == "abstract_pointer_declarator"
                    && text(*ptr, s) == "*")
                    .then(|| text(*name, s))
            });
        if params.insert(id, ty).is_some() {
            blocked.insert(id);
        }
    }
    let Some(b) = kids(m).find(|x| x.kind() == "compound_statement") else {
        return;
    };
    let mut msgs = vec![];
    let mut stack = vec![(b, 0usize)];
    let mut budget = 0;
    while let Some((n, depth)) = stack.pop() {
        budget += 1;
        if budget > 200_000 || depth > 96 {
            return;
        }
        if matches!(
            n.kind(),
            "block_literal" | "function_definition" | "method_definition"
        ) {
            continue;
        }
        if n.kind() == "message_expression" {
            msgs.push(n);
        }
        if n.kind() == "assignment_expression" {
            if let Some(id) = field(n, "left").filter(|x| x.kind() == "identifier") {
                blocked.insert(text(id, s));
            }
        }
        if n.kind() == "declaration" {
            let mut c = n.walk();
            for mut d in n.children_by_field_name("declarator", &mut c) {
                while !matches!(d.kind(), "identifier" | "type_identifier") {
                    let Some(next) = field(d, "declarator") else {
                        break;
                    };
                    d = next;
                }
                if d.kind() == "identifier" {
                    blocked.insert(text(d, s));
                }
            }
        }
        stack.extend(kids(n).map(|k| (k, depth + 1)));
    }
    for n in msgs {
        let Some(r) = field(n, "receiver").filter(|x| x.kind() == "identifier") else {
            continue;
        };
        let receiver = text(r, s);
        if blocked.contains(receiver) {
            continue;
        }
        let (owner, class_method, class_receiver) = if receiver == "self" {
            (class, method.class_method, false)
        } else if let Some(Some(ty)) = params.get(receiver) {
            (*ty, false, false)
        } else if !params.contains_key(receiver)
            && receiver
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_uppercase)
        {
            (receiver, true, true)
        } else {
            continue;
        };
        let names = (0..n.child_count())
            .filter(|&i| n.field_name_for_child(i as u32) == Some("method"))
            .filter_map(|i| n.child(i))
            .map(|k| text(k, s))
            .collect();
        let arity = (0..n.child_count())
            .filter_map(|i| n.child(i))
            .filter(|k| k.kind() == ":")
            .count();
        let Some(name) = selector_name(names, arity) else {
            continue;
        };
        u.sites.push(Site {
            caller: caller.into(),
            owner: owner.into(),
            key: Selector { class_method, name },
            class_receiver,
            at: point(n, s),
            receiver_at: point(r, s),
        });
    }
}
