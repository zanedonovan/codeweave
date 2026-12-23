//! An extension declaration and an ArkUI component attribute in the same file.
//! Receivers are CST fields; a property called "width" elsewhere is irrelevant.
use super::*;
fn basic(s: &str) -> bool {
    matches!(s, "Text" | "Button" | "Column" | "Row" | "List" | "Image")
}
fn decorator(n: Node<'_>, src: &str, k: &str) -> bool {
    children(n).filter(|c| c.kind() == "decorator").any(|d| {
        d.named_child(0)
            .is_some_and(|id| id.kind() == "identifier" && text(id, src) == k)
    })
}
fn receiver<'a>(f: Node<'_>, src: &'a str) -> Option<&'a str> {
    let mut ds = children(f).filter(|c| c.kind() == "decorator");
    let d = ds.next()?;
    if ds.next().is_some() {
        return None;
    }
    let e = d.named_child(0)?;
    let id = e.child_by_field_name("function")?;
    if id.kind() != "identifier" || text(id, src) != "Extend" {
        return None;
    }
    let a = e.child_by_field_name("arguments")?;
    let r = a.named_child(0)?;
    let s = text(r, src);
    (a.named_child_count() == 1 && r.kind() == "identifier" && basic(s)).then_some(s)
}
pub(super) fn edges(f: &GraphFile, root: Node, s: &str) -> Vec<Edge> {
    if s.len() > 128 * 1024
        || children(root)
            .any(|n| !matches!(n.kind(), "function_declaration" | "struct_declaration"))
    {
        return vec![];
    }
    let mut shadow = BTreeSet::new();
    let mut counts = BTreeMap::new();
    walk(root, |n| {
        if let Some(name) = n
            .child_by_field_name("name")
            .or_else(|| n.child_by_field_name("pattern"))
        {
            let id = text(name, s);
            if matches!(id, "Extend" | "Component") || basic(id) {
                shadow.insert(id);
            }
            if n.kind() == "function_declaration" {
                *counts.entry(id).or_insert(0) += 1;
            }
        }
    });
    if shadow.contains("Extend") || shadow.contains("Component") {
        return vec![];
    }
    let declarations = Declared::of(f, &["function", "method"]);
    let refs = References::of(f, "calls", s);
    let mut ext = BTreeMap::new();
    for n in children(root).filter(|n| n.kind() == "function_declaration") {
        let Some(recv) = receiver(n, s) else { continue };
        let Some(id) = n.child_by_field_name("name") else {
            continue;
        };
        let name = text(id, s);
        let Some(params) = n.child_by_field_name("parameters") else {
            continue;
        };
        if shadow.contains(recv)
            || counts.get(name) != Some(&1)
            || !children(params).all(|p| {
                p.kind() == "required_parameter" && p.child_by_field_name("value").is_none()
            })
        {
            continue;
        }
        if let Some(decl) = declarations.single(n.start_position().row, name) {
            ext.insert((recv, name, children(params).count()), decl.id.as_str());
        }
    }
    let mut out = vec![];
    for st in
        children(root).filter(|n| n.kind() == "struct_declaration" && decorator(*n, s, "Component"))
    {
        let Some(body) = st.child_by_field_name("body") else {
            continue;
        };
        for m in children(body).filter(|m| {
            m.kind() == "method_definition"
                && m.child_by_field_name("name")
                    .is_some_and(|id| text(id, s) == "build")
        }) {
            let Some(build) = declarations.single(m.start_position().row, "build") else {
                continue;
            };
            walk(m, |n| {
                if n.kind() != "arkui_component_expression" {
                    return;
                }
                let Some(recv) = n
                    .child_by_field_name("function")
                    .filter(|c| c.kind() == "identifier")
                    .map(|c| text(c, s))
                else {
                    return;
                };
                // Property and arguments are ordered fields of the same component.
                let mut c = n.walk();
                if !c.goto_first_child() {
                    return;
                }
                loop {
                    if c.field_name() == Some("property") {
                        let prop = c.node();
                        let name = text(prop, s);
                        if !c.goto_next_sibling() {
                            break;
                        }
                        let args = c.node();
                        if c.field_name() != Some("arguments") {
                            continue;
                        }
                        if let (Some(target), Some(r)) = (
                            ext.get(&(recv, name, children(args).count())),
                            refs.at(prop, &format!(".{name}")),
                        ) {
                            if r.from_node_id == build.id {
                                out.push(Edge{source:build.id.clone(),target:(*target).into(),kind:"calls".into(),line:Some(r.line),column:Some(r.column),provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"arkui-local-extend","runtimeVerified":false})});
                            }
                        }
                    }
                    if !c.goto_next_sibling() {
                        break;
                    }
                }
            });
        }
    }
    out
}
