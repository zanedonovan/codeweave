//! Python compiler occurrences must refer to exact source declaration and
//! invocation identifiers, not an enclosing declaration or adjacent spelling.
use super::rust_names::Names;
use crate::factory_sites::{children, exact_one, text, tree};
use cg_core::{GraphFile, Node as GraphNode};
use std::collections::{BTreeMap, BTreeSet};

type Span = (usize, usize, usize);

#[derive(Default)]
pub(super) struct Syntax {
    pub names: Names,
    pub calls: BTreeSet<Span>,
}

fn span(n: cg_kernel::ts::Node<'_>) -> Option<Span> {
    let (a, z) = (n.start_position(), n.end_position());
    (a.row == z.row && a.column < z.column).then_some((a.row, a.column, z.column))
}

type Invocation<'a> = (cg_kernel::ts::Node<'a>, Vec<cg_kernel::ts::Node<'a>>);
fn invoked_name(n: cg_kernel::ts::Node<'_>) -> Option<Invocation<'_>> {
    if n.kind() != "call"
        || !matches!(
            n.child_by_field_name("arguments")?.kind(),
            "argument_list" | "generator_expression"
        )
    {
        return None;
    }
    let mut callee = n.child_by_field_name("function")?;
    let mut wrappers = Vec::new();
    while callee.kind() == "parenthesized_expression" {
        wrappers.push(callee);
        callee = exact_one(children(callee))?;
    }
    match callee.kind() {
        // scip-python 0.6.8 actually reports (f) as the occurrence
        // range. Admit the exact single-name wrappers, not a whole
        // member expression which could instead denote its receiver.
        "identifier" => Some((callee, wrappers)),
        "attribute" => callee
            .child_by_field_name("attribute")
            .filter(|n| n.kind() == "identifier")
            .map(|name| (name, Vec::new())),
        _ => None,
    }
}

fn declared_name(n: cg_kernel::ts::Node<'_>) -> Option<cg_kernel::ts::Node<'_>> {
    let name = match n.kind() {
        "function_definition" | "class_definition" => n.child_by_field_name("name")?,
        "assignment" => n.child_by_field_name("left")?,
        _ => return None,
    };
    (name.kind() == "identifier").then_some(name)
}

fn compatible(declaration: &str, kind: &str) -> bool {
    match declaration {
        "function_definition" => matches!(kind, "function" | "method"),
        "class_definition" => kind == "class",
        "assignment" => matches!(kind, "variable" | "constant"),
        _ => false,
    }
}

pub(super) fn inspect(f: &GraphFile, src: &str) -> Syntax {
    let Some(t) = tree("python", src) else {
        return Syntax::default();
    };
    let mut ids = BTreeMap::<&str, usize>::new();
    for n in &f.nodes {
        *ids.entry(&n.id).or_default() += 1;
    }
    let mut anchors = BTreeMap::<(usize, &str), Vec<&GraphNode>>::new();
    for (i, p) in crate::lexical::positioned_offsets(
        src,
        f.nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| !matches!(n.kind.as_str(), "file" | "import"))
            .map(|(i, n)| (i, n.start_line, n.start_column)),
    ) {
        let n = &f.nodes[i];
        anchors.entry((p, &n.name)).or_default().push(n);
    }
    let mut result = Syntax::default();
    let mut names = BTreeMap::<Span, Vec<&str>>::new();
    let mut stack = vec![t.root_node()];
    while let Some(n) = stack.pop() {
        stack.extend(children(n));
        if let Some((name, wrappers)) = invoked_name(n) {
            result.calls.extend(span(name));
            result.calls.extend(wrappers.into_iter().filter_map(span));
        }
        let Some(name) = declared_name(n) else {
            continue;
        };
        let Some([node]) = anchors
            .get(&(n.start_byte(), text(name, src)))
            .map(Vec::as_slice)
        else {
            continue;
        };
        if !compatible(n.kind(), &node.kind) || ids.get(node.id.as_str()) != Some(&1) {
            continue;
        }
        if let Some(s) = span(name) {
            names.entry(s).or_default().push(&node.id);
        }
    }
    result.names = names
        .into_iter()
        .filter_map(|(s, ns)| {
            let [id] = ns.as_slice() else { return None };
            Some((s, (*id).into()))
        })
        .collect();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spans(src: &str, line: usize, word: &str) -> Vec<Span> {
        src.lines()
            .nth(line)
            .unwrap()
            .match_indices(word)
            .map(|(col, name)| (line, col, col + name.len()))
            .collect()
    }

    #[test]
    fn exact_python_declaration_identifiers_are_unique_not_body_spelling() {
        let s = "@staticmethod\r\nasync def café():\r\n    return café()\r\nclass A:\r\n    def charge(self):\r\n        return self.charge()\r\nclass B:\r\n    def charge(self): return 'charge'\r\nRATE = 3\r\ndef outer():\r\n    def nested(): return 1\r\n    return nested()\r\n";
        let f = cg_extract::extract("test.py", s, "python").unwrap();
        let syn = inspect(&f, s);
        let cafe = spans(s, 1, "café")[0];
        let first = spans(s, 4, "charge")[0];
        let second = spans(s, 7, "charge");
        assert!(syn.names.contains_key(&cafe), "{:?}", syn.names);
        assert!(syn.names.contains_key(&first) && syn.names.contains_key(&second[0]));
        assert_ne!(syn.names[&first], syn.names[&second[0]]);
        for not_a_declaration in [
            spans(s, 2, "café")[0],
            spans(s, 5, "charge")[0],
            second[1],
            spans(s, 11, "nested")[0],
        ] {
            assert!(!syn.names.contains_key(&not_a_declaration));
        }
        assert!(syn.names.contains_key(&spans(s, 8, "RATE")[0]));
        assert!(syn.names.contains_key(&spans(s, 10, "nested")[0]));
        let mut duplicate = f.clone();
        let n = f.nodes.iter().find(|n| n.id == syn.names[&first]).unwrap();
        duplicate.nodes.push(n.clone());
        assert!(!inspect(&duplicate, s).names.contains_key(&first));
        duplicate.nodes.last_mut().unwrap().id.push_str("-other");
        assert!(!inspect(&duplicate, s).names.contains_key(&first));

        // The first declaration still has just one coordinate row. An ID
        // repeated at a different declaration anchor is independently unsafe.
        let mut duplicate_id = f.clone();
        let other = f
            .nodes
            .iter()
            .find(|n| n.id == syn.names[&second[0]])
            .unwrap();
        let mut misplaced = n.clone();
        misplaced.start_line = other.start_line;
        misplaced.start_column = other.start_column;
        duplicate_id.nodes.push(misplaced);
        let checked = inspect(&duplicate_id, s);
        assert!(!checked.names.contains_key(&first));
        assert!(!checked.names.contains_key(&second[0]));
        assert!(checked.names.contains_key(&cafe));
        assert!(inspect(&f, "def broken(:").names.is_empty());
    }

    #[test]
    fn exact_python_invoked_name_including_parentheses_and_generator_arguments() {
        let s = "def f(x): return x\r\ndef use(x):\r\n    direct=f(x)\r\n    wrapped=(f)(x)\r\n    text='💡'; peer=((a.charge))(x)\r\n    bare=(a.charge)\r\n    arg=g(a.charge)\r\n    seq=(f,g)[0](x)\r\n    return f(v for v in x)\r\n";
        let f = cg_extract::extract("test.py", s, "python").unwrap();
        let c = inspect(&f, s).calls;
        let expected = [
            spans(s, 2, "f")[0],
            spans(s, 3, "f")[0],
            spans(s, 3, "(f)")[0],
            spans(s, 4, "charge")[0],
            spans(s, 6, "g")[1],
            spans(s, 8, "f")[0],
        ]
        .into_iter()
        .collect::<BTreeSet<_>>();
        assert_eq!(c, expected);
        assert!(inspect(&f, "def broken(:").calls.is_empty());
    }
}
