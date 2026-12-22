//! Sidekiq enqueue -> the job class's direct instance method. Based on the MIT
//! SpannerCG sidekiq-dispatch pass; here mixins and calls must be actual Ruby AST.
use cg_core::{Edge, GraphFile, Node as Symbol};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn constant(n: Node<'_>, src: &str) -> Option<String> {
    match n.kind() {
        "constant" => Some(src[n.byte_range()].into()),
        "scope_resolution" => {
            let tail = n.child_by_field_name("name")?;
            if tail.kind() != "constant" {
                return None;
            }
            let prefix = match n.child_by_field_name("scope") {
                Some(scope) => constant(scope, src)?,
                None => String::new(),
            };
            Some(format!("{prefix}::{}", &src[tail.byte_range()]))
        }
        _ => None,
    }
}
fn named(n: Node<'_>, f: &str, src: &str) -> Option<String> {
    constant(n.child_by_field_name(f)?, src)
}
fn full(n: Node<'_>, src: &str) -> Option<String> {
    let mut owners = Vec::new();
    let mut next = Some(n);
    while let Some(p) = next {
        if matches!(p.kind(), "class" | "module") {
            let name = named(p, "name", src)?;
            let absolute = name.starts_with("::");
            owners.push(name.trim_start_matches("::").to_owned());
            if absolute {
                break;
            }
        }
        next = p.parent();
    }
    owners.reverse();
    Some(owners.join("::"))
}
fn method_name<'a>(n: Node<'_>, src: &'a str, f: &str) -> Option<&'a str> {
    n.child_by_field_name(f).map(|name| &src[name.byte_range()])
}
fn include(n: Node<'_>, src: &str) -> bool {
    n.kind() == "call"
        && n.child_by_field_name("receiver").is_none()
        && method_name(n, src, "method") == Some("include")
        && n.child_by_field_name("arguments").is_some_and(|args| {
            children(args).any(|a| {
                constant(a, src).is_some_and(|x| {
                    matches!(
                        x.trim_start_matches("::"),
                        "Sidekiq::Worker" | "Sidekiq::Job"
                    )
                })
            })
        })
}
type Key = (u32, usize, String);
fn key(n: Node<'_>, src: &str, name: &str) -> Key {
    let pos = n.start_byte();
    let line = &src[pos - n.start_position().column..pos];
    (
        n.start_position().row as u32 + 1,
        line.encode_utf16().count(),
        name.into(),
    )
}
fn one<'a>(idx: &'a BTreeMap<Key, Vec<&'a str>>, key: Key) -> Option<&'a str> {
    match idx.get(&key)?.as_slice() {
        [id] => Some(id),
        _ => None,
    }
}
#[derive(Default)]
pub(crate) struct Bridge {
    // All declarations are recorded, not just workers: reopened or contradictory
    // classes make a candidate ambiguous instead of silently overriding it.
    classes: BTreeMap<String, Vec<(String, Option<String>)>>,
    sites: Vec<(String, String, String, String, u32)>,
}
impl Bridge {
    pub(crate) fn scan(&mut self, f: &GraphFile, src: &str) {
        if f.language != "ruby" || !f.path.ends_with(".rb") {
            return;
        }
        let mut p = Parser::new();
        let Some(tree) = cg_kernel::grammar_for("ruby")
            .and_then(|g| p.set_language(&g).ok())
            .and_then(|_| p.parse(src, None))
            .filter(|t| !t.root_node().has_error())
        else {
            return;
        };
        let mut methods = BTreeMap::<Key, Vec<&str>>::new();
        for Symbol {
            id,
            kind,
            name,
            start_line,
            start_column,
            ..
        } in &f.nodes
        {
            if matches!(kind.as_str(), "function" | "method") {
                methods
                    .entry((*start_line, *start_column as usize, name.clone()))
                    .or_default()
                    .push(id)
            }
        }
        let mut stack = vec![tree.root_node()];
        while let Some(n) = stack.pop() {
            stack.extend(children(n));
            if n.kind() == "class" {
                let Some(q) = full(n, src) else { continue };
                let id = n.child_by_field_name("body").and_then(|body| {
                    if !children(body).any(|c| include(c, src)) {
                        return None;
                    }
                    let mut performs = children(body).filter(|c| {
                        c.kind() == "method" && method_name(*c, src, "name") == Some("perform")
                    });
                    let method = performs.next()?;
                    if performs.next().is_some() {
                        return None;
                    }
                    one(&methods, key(method, src, "perform")).map(str::to_owned)
                });
                self.classes
                    .entry(q)
                    .or_default()
                    .push((f.path.clone(), id));
            } else if n.kind() == "call"
                && matches!(
                    method_name(n, src, "method"),
                    Some("perform_async" | "perform_in" | "perform_at")
                )
            {
                let Some(receiver) = named(n, "receiver", src) else {
                    continue;
                };
                let mut scope = n.parent();
                let mut owner = None;
                while let Some(a) = scope {
                    if matches!(a.kind(), "method" | "singleton_method") {
                        owner = Some(a);
                        break;
                    }
                    if matches!(a.kind(), "class" | "module" | "singleton_class") {
                        break;
                    }
                    scope = a.parent();
                }
                let Some(owner) = owner else { continue };
                let Some(id) = method_name(owner, src, "name")
                    .and_then(|name| one(&methods, key(owner, src, name)))
                else {
                    continue;
                };
                let Some(ns) = full(owner, src) else { continue };
                self.sites.push((
                    f.path.clone(),
                    id.into(),
                    receiver,
                    ns,
                    n.start_position().row as u32 + 1,
                ));
            }
        }
    }
    fn lookup(&self, receiver: &str, namespace: &str) -> Option<&[(String, Option<String>)]> {
        let name = receiver.trim_start_matches("::");
        if receiver.starts_with("::") {
            return self.classes.get(name).map(Vec::as_slice);
        }
        let mut scope = Some(namespace);
        while let Some(ns) = scope {
            let q = if ns.is_empty() {
                name.into()
            } else {
                format!("{ns}::{name}")
            };
            if let Some(matches) = self.classes.get(&q) {
                return Some(matches);
            }
            scope = if ns.is_empty() {
                None
            } else {
                Some(ns.rsplit_once("::").map_or("", |(parent, _)| parent))
            };
        }
        None
    }
    pub(crate) fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        let mut seen = BTreeSet::new();
        // AST worklist traversal order is not lexical. Keep the first enqueue site,
        // and make the per-file work cap independent of traversal implementation.
        let mut sites = self.sites.iter().collect::<Vec<_>>();
        sites.sort_by_key(|s| (&s.0, s.4));
        for (path, caller, receiver, ns, line) in sites {
            if covered.contains(path.as_str()) {
                continue;
            }
            let Some([(to, Some(target))]) = self.lookup(receiver, ns) else {
                continue;
            };
            if covered.contains(to.as_str())
                || caller == target
                || out.get(path).is_some_and(|edges| edges.len() >= 80)
                || !seen.insert((caller, target))
            {
                continue;
            }
            out.entry(path.clone()).or_default().push(Edge{source:caller.clone(),target:target.clone(),kind:"calls".into(),line:Some(*line),provenance:"heuristic".into(),metadata:serde_json::json!({"synthesizedBy":"sidekiq-dispatch","via":receiver,"registeredAt":format!("{path}:{line}")}),..Default::default()});
        }
        out
    }
}
