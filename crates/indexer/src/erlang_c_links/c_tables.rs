// MIT. Conservative Rust implementation of the upstream fn-pointer-dispatch
// typed (struct, field) contract. Local C/C++ translations only; reject
// unknown/multiply-declared table or receiver types rather than guess.
use super::*;
type Layout = Vec<(String, bool)>;
fn declarator(n: Node) -> Option<Node> {
    let mut c = n;
    for _ in 0..96 {
        if matches!(c.kind(), "field_identifier" | "identifier") {
            return Some(c);
        }
        c = field(c, "declarator").or_else(|| {
            if c.kind() == "parenthesized_declarator" {
                c.named_child(0)
            } else {
                None
            }
        })?;
    }
    None
}
fn layout(n: Node, s: &str) -> Option<Layout> {
    let b = field(n, "body")?;
    let mut slots = vec![];
    for d in children(b) {
        if d.kind() == "comment" {
            continue;
        }
        if d.kind() != "field_declaration" {
            return None;
        }
        let mut c = d.walk();
        let mut seen = false;
        for decl in d.children_by_field_name("declarator", &mut c) {
            let id = declarator(decl)?;
            let ptr = decl.kind() == "function_declarator"
                && field(decl, "declarator")
                    .filter(|p| p.kind() == "parenthesized_declarator")
                    .and_then(|p| p.named_child(0))
                    .is_some_and(|p| p.kind() == "pointer_declarator");
            slots.push((text(s, id).into(), ptr));
            seen = true;
        }
        if !seen {
            return None;
        }
    }
    Some(slots)
}
fn tag<'s>(d: Node, s: &'s str) -> Option<&'s str> {
    let t = field(d, "type")?;
    if t.kind() != "struct_specifier" {
        return None;
    }
    Some(text(s, field(t, "name")?))
}
fn reg_value(n: Node, s: &str) -> Option<String> {
    let f = if n.kind() == "pointer_expression"
        && field(n, "operator").is_some_and(|c| text(s, c) == "&")
    {
        field(n, "argument")?
    } else {
        n
    };
    (f.kind() == "identifier").then(|| text(s, f).into())
}
fn registration(
    n: Node,
    st: &str,
    slots: &Layout,
    s: &str,
    table: &mut BTreeMap<(String, String), BTreeSet<String>>,
) {
    let mut i = 0;
    for v in children(n) {
        if v.kind() == "comment" {
            continue;
        }
        let val = if v.kind() == "initializer_pair" {
            let Some(d) = field(v, "designator")
                .filter(|d| d.kind() == "field_designator")
                .and_then(|d| find(d, "field_identifier"))
            else {
                continue;
            };
            let name = text(s, d);
            let Some(idx) = slots.iter().position(|(f, _)| f == name) else {
                continue;
            };
            i = idx;
            let Some(value) = field(v, "value") else {
                continue;
            };
            value
        } else {
            v
        };
        if let Some((name, true)) = slots.get(i) {
            if let Some(f) = reg_value(val, s) {
                table
                    .entry((st.into(), name.clone()))
                    .or_default()
                    .insert(f);
            }
        }
        i += 1;
    }
}
pub(super) fn edges(g: &GraphFile, s: &str, root: Node) -> Option<Vec<Edge>> {
    if !s.contains("struct") {
        return None;
    }
    let mut layouts: BTreeMap<String, Option<Layout>> = BTreeMap::new();
    let mut funcs: BTreeMap<&str, Option<&str>> = BTreeMap::new();
    for n in &g.nodes {
        if n.kind == "function" {
            funcs
                .entry(&n.name)
                .and_modify(|f| *f = None)
                .or_insert(Some(&n.id));
        }
    }
    let top = children(root);
    for &n in &top {
        let t = if n.kind() == "struct_specifier" {
            Some(n)
        } else if n.kind() == "declaration" {
            field(n, "type").filter(|t| t.kind() == "struct_specifier")
        } else {
            None
        };
        if let Some(t) = t.filter(|t| field(*t, "body").is_some()) {
            if let Some(name) = field(t, "name") {
                layouts
                    .entry(text(s, name).into())
                    .and_modify(|t| *t = None)
                    .or_insert_with(|| layout(t, s));
            }
        }
    }
    let mut table = BTreeMap::new();
    for &decl in &top {
        if decl.kind() != "declaration" {
            continue;
        }
        let Some(st) = tag(decl, s) else { continue };
        let Some(Some(slots)) = layouts.get(st) else {
            continue;
        };
        for init in children(decl)
            .into_iter()
            .filter(|n| n.kind() == "init_declarator")
        {
            let Some(var) = field(init, "declarator") else {
                continue;
            };
            let Some(value) = field(init, "value").filter(|n| n.kind() == "initializer_list")
            else {
                continue;
            };
            if var.kind() == "array_declarator" {
                for row in children(value)
                    .into_iter()
                    .filter(|n| n.kind() == "initializer_list")
                {
                    registration(row, st, slots, s, &mut table)
                }
            } else if var.kind() == "identifier" {
                registration(value, st, slots, s, &mut table)
            }
        }
    }
    if table.is_empty() {
        return None;
    }
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    for f in top
        .into_iter()
        .filter(|n| n.kind() == "function_definition")
    {
        let Some(fd) = field(f, "declarator") else {
            continue;
        };
        let Some(name) = declarator(fd).map(|id| text(s, id)) else {
            continue;
        };
        let Some(Some(owner)) = funcs.get(name) else {
            continue;
        };
        let Some(args) = field(fd, "parameters") else {
            continue;
        };
        let Some(body) = field(f, "body") else {
            continue;
        };
        let mut receivers: BTreeMap<String, Option<&str>> = BTreeMap::new();
        for p in children(args)
            .into_iter()
            .filter(|p| p.kind() == "parameter_declaration")
        {
            let Some(d) = field(p, "declarator") else {
                continue;
            };
            let Some(id) = declarator(d) else { continue };
            let ty = tag(p, s).filter(|_| matches!(d.kind(), "pointer_declarator" | "identifier"));
            receivers.insert(text(s, id).into(), ty);
        }
        // Dropping shadowed parameter names is safer than unqualified name matching.
        traverse(body, |n| {
            if n.kind() == "declaration" {
                let mut c = n.walk();
                for d in n.children_by_field_name("declarator", &mut c) {
                    if let Some(id) = declarator(d) {
                        receivers.remove(text(s, id));
                    }
                }
            }
        });
        traverse(body, |call| {
            if call.kind() != "call_expression" {
                return;
            }
            let Some(m) = field(call, "function").filter(|n| n.kind() == "field_expression") else {
                return;
            };
            let Some(recv) = field(m, "argument").filter(|n| n.kind() == "identifier") else {
                return;
            };
            let Some(Some(st)) = receivers.get(text(s, recv)) else {
                return;
            };
            let Some(id) = field(m, "field") else { return };
            let member = text(s, id);
            let Some(regs) = table.get(&(st.to_string(), member.to_string())) else {
                return;
            };
            if regs.len() > 300 {
                return;
            }
            let (line, col) = position(call, s);
            for f in regs {
                if let Some(Some(target)) = funcs.get(f.as_str()) {
                    if target != owner && seen.insert((*owner, *target)) {
                        out.push(Edge{source:(*owner).into(),target:(*target).into(),kind:"calls".into(),line:Some(line),column:Some(col),provenance:"heuristic".into(),
            metadata:serde_json::json!({"synthesizedBy":"fn-pointer-dispatch","via":format!("{st}.{member}"),"registeredAt":format!("{}:{line}",g.path),"dispatchAt":format!("{}:{line}",g.path)})});
                    }
                }
            }
        });
    }
    (!out.is_empty()).then_some(out)
}
