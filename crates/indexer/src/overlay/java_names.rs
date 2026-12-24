//! Exact source certificates for Java compiler definitions and invocations.
//! The compiler still supplies the complete symbol identity. A same-spelled
//! token in a declaration body is not independent declaration evidence.
use crate::factory_sites::{children, text, tree};
use cg_core::{GraphFile, Node as GraphNode};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

type Span = (usize, usize, usize);

#[derive(Default)]
pub(super) struct Syntax {
    names: BTreeMap<Span, Name>,
    calls: BTreeSet<Span>,
}

struct Name {
    id: String,
    shape: &'static str,
    constructor: bool,
}

impl Syntax {
    pub(super) fn definition(
        &self,
        span: Span,
        token: &str,
        name: &str,
        shape: &str,
    ) -> Option<&str> {
        let n = self.names.get(&span)?;
        // Actual scip-javac emits a Method descriptor named <init> on the
        // explicit constructor's ordinary source class identifier. Implicit
        // constructors share the class declaration range and never enter this
        // branch, because that declaration is a Type.
        (n.shape == shape
            && if n.constructor {
                name == "<init>"
            } else {
                token == name
            })
        .then_some(n.id.as_str())
    }

    pub(super) fn invoked(&self, span: Span, token: &str, name: &str, shape: &str) -> bool {
        shape == "method" && token == name && self.calls.contains(&span)
    }
}

fn span(n: Node<'_>) -> Option<Span> {
    let (a, z) = (n.start_position(), n.end_position());
    (a.row == z.row && a.column < z.column).then_some((a.row, a.column, z.column))
}

fn named_type(n: Node<'_>) -> bool {
    matches!(
        n.kind(),
        "class_declaration"
            | "interface_declaration"
            | "annotation_type_declaration"
            | "enum_declaration"
    )
}

fn identifier(n: Node<'_>) -> Option<Node<'_>> {
    n.child_by_field_name("name")
        .filter(|n| n.kind() == "identifier")
}

type Collision<'s> = (&'static str, &'s str, usize);

/// Publication can genuinely disambiguate same-line declarations using
/// distinct full graph rows. Raw or incomplete graphs cannot certify that
/// every source declaration in a name/kind/line collision group survived.
/// Include unsupported/local members in the veto-only census, too.
fn collision<'s>(decl: Node<'_>, src: &'s str) -> Option<Collision<'s>> {
    let kind = match decl.kind() {
        "class_declaration" | "record_declaration" => "class",
        "interface_declaration" | "annotation_type_declaration" => "interface",
        "enum_declaration" => "enum",
        "method_declaration"
        | "constructor_declaration"
        | "compact_constructor_declaration"
        | "annotation_type_element_declaration" => "method",
        "variable_declarator"
            if decl.parent().is_some_and(|p| {
                matches!(p.kind(), "field_declaration" | "constant_declaration")
            }) =>
        {
            "field-or-constant"
        }
        "enum_constant" => "enum-member",
        _ => return None,
    };
    Some((
        kind,
        text(identifier(decl)?, src),
        decl.start_position().row,
    ))
}

fn compatible(decl: &str, graph: &str) -> Option<&'static str> {
    match (decl, graph) {
        ("class_declaration", "class")
        | ("interface_declaration" | "annotation_type_declaration", "interface")
        | ("enum_declaration", "enum") => Some("type"),
        ("method_declaration" | "constructor_declaration", "method") => Some("method"),
        ("variable_declarator", "field" | "constant") | ("enum_constant", "enum_member") => {
            Some("term")
        }
        _ => None,
    }
}

/// Descend only through genuine named type-member bodies, never through an
/// enclosing method body, initializer, record, local/anonymous class or
/// expression. A field uses the actual variable-declarator start, not its
/// surrounding type/modifier wrapper.
fn declarations(root: Node<'_>) -> Vec<(Node<'_>, Node<'_>)> {
    let mut out = vec![];
    let mut types: Vec<_> = children(root).filter(|n| named_type(*n)).collect();
    while let Some(ty) = types.pop() {
        let Some(name) = identifier(ty) else { continue };
        out.push((ty, name));
        let Some(body) = ty.child_by_field_name("body") else {
            continue;
        };
        if !matches!(
            body.kind(),
            "class_body" | "interface_body" | "annotation_type_body" | "enum_body"
        ) {
            continue;
        }
        let members = children(body).flat_map(|n| {
            if n.kind() == "enum_body_declarations" && body.kind() == "enum_body" {
                children(n).collect::<Vec<_>>()
            } else {
                vec![n]
            }
        });
        for member in members {
            match member.kind() {
                "method_declaration" => {
                    if let Some(name) = identifier(member) {
                        out.push((member, name));
                    }
                }
                "constructor_declaration" if ty.kind() == "class_declaration" => {
                    // Name alignment and the graph row below also require
                    // the actual declaration, never an implicit constructor
                    // synthesized from a class type occurrence.
                    if let Some(name) = identifier(member) {
                        out.push((member, name));
                    }
                }
                "field_declaration" => {
                    for decl in children(member).filter(|n| n.kind() == "variable_declarator") {
                        if let Some(name) = identifier(decl) {
                            out.push((decl, name));
                        }
                    }
                }
                "enum_constant" if ty.kind() == "enum_declaration" => {
                    if let Some(name) = identifier(member) {
                        out.push((member, name));
                    }
                }
                _ if named_type(member) => types.push(member),
                _ => (),
            }
        }
    }
    out
}

pub(super) fn inspect(f: &GraphFile, src: &str) -> Syntax {
    // Java Unicode escape translation precedes parsing. The raw CST does
    // not certify the producer's translated token coordinates.
    if src.contains("\\u") {
        return Syntax::default();
    }
    let Some(t) = tree("java", src) else {
        return Syntax::default();
    };
    let mut ids = BTreeMap::<&str, usize>::new();
    for n in &f.nodes {
        *ids.entry(&n.id).or_default() += 1;
    }
    // The existing point conversion has no terminal character for a
    // declaration ending at EOF without a newline. A coordinate-only
    // sentinel exposes that real final byte boundary; the CST stays on src.
    let coordinate_src = if src.ends_with('\n') {
        std::borrow::Cow::Borrowed(src)
    } else {
        std::borrow::Cow::Owned(format!("{src}\n"))
    };
    let offsets: BTreeMap<_, _> = crate::lexical::positioned_offsets(
        &coordinate_src,
        f.nodes.iter().enumerate().flat_map(|(i, n)| {
            [
                (2 * i, n.start_line, n.start_column),
                (2 * i + 1, n.end_line, n.end_column),
            ]
        }),
    )
    .into_iter()
    .collect();
    let mut anchors = BTreeMap::<(usize, &str), Vec<(&GraphNode, Option<usize>)>>::new();
    for (i, n) in f.nodes.iter().enumerate() {
        if matches!(n.kind.as_str(), "file" | "import") {
            continue;
        }
        if let Some(&start) = offsets.get(&(2 * i)) {
            // Include even a competing row with an invalid end range in the
            // coordinate census; unsupported rows cannot certify uniqueness.
            anchors
                .entry((start, &n.name))
                .or_default()
                .push((n, offsets.get(&(2 * i + 1)).copied()));
        }
    }
    let mut names = BTreeMap::<Span, Vec<(Collision<'_>, Name)>>::new();
    for (decl, name) in declarations(t.root_node()) {
        let spelling = text(name, src);
        let Some([(node, end)]) = anchors
            .get(&(decl.start_byte(), spelling))
            .map(Vec::as_slice)
        else {
            continue;
        };
        let Some(shape) = compatible(decl.kind(), &node.kind) else {
            continue;
        };
        if ids.get(node.id.as_str()) != Some(&1)
            || node.file_path != f.path
            || node.language != "java"
            || *end != Some(decl.end_byte())
        {
            continue;
        }
        let constructor = decl.kind() == "constructor_declaration";
        if constructor {
            let Some(owner) = decl.parent().and_then(|b| b.parent()).and_then(identifier) else {
                continue;
            };
            if text(owner, src) != spelling {
                continue;
            }
        }
        if let (Some(s), Some(group)) = (span(name), collision(decl, src)) {
            names.entry(s).or_default().push((
                group,
                Name {
                    id: node.id.clone(),
                    shape,
                    constructor,
                },
            ));
        }
    }
    let mut calls = BTreeSet::new();
    let mut counts = BTreeMap::<Collision<'_>, usize>::new();
    let mut stack = vec![t.root_node()];
    while let Some(n) = stack.pop() {
        stack.extend(children(n));
        if let Some(group) = collision(n, src) {
            *counts.entry(group).or_default() += 1;
        }
        if n.kind() == "method_invocation"
            && n.child_by_field_name("arguments")
                .is_some_and(|a| a.kind() == "argument_list")
        {
            calls.extend(identifier(n).and_then(span));
        }
    }
    let mut certified = BTreeMap::<Collision<'_>, usize>::new();
    let unique: Vec<_> = names
        .into_iter()
        .filter_map(|(s, mut rows)| (rows.len() == 1).then(|| (s, rows.pop().unwrap())))
        .collect();
    for (_, (group, _)) in &unique {
        *certified.entry(*group).or_default() += 1;
    }
    Syntax {
        names: unique
            .into_iter()
            .filter_map(|(s, (group, name))| {
                (counts.get(&group) == certified.get(&group)).then_some((s, name))
            })
            .collect(),
        calls,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spans(src: &str, row: usize, word: &str) -> Vec<Span> {
        src.lines()
            .nth(row)
            .unwrap()
            .match_indices(word)
            .map(|(start, name)| (row, start, start + name.len()))
            .collect()
    }
    #[test]
    fn exact_java_declarations_and_descriptor_categories_and_duplicate_ids() {
        let s = "class A {\r\n int x=1,y=2;\r\n A() {}\r\n int pay(int n) { return n==0?1:pay(n-1); }\r\n int pay(String label) { return label.length(); }\r\n class Nested { int pay(int n) {return n;} }\r\n void local() { class Local {} }\r\n}\r\ninterface I { int pay(int n); }\r\nenum E { OK, WAIT; }\r\nclass Collision {int twice(int a){return a;} int twice(String a){return 1;}}\r\n";
        let f = cg_extract::extract("A.java", s, "java").unwrap();
        let syn = inspect(&f, s);
        let d = |row, word, kind| syn.definition(spans(s, row, word)[0], word, word, kind);
        let a = d(0, "A", "type").unwrap();
        assert_eq!(d(0, "A", "method"), None);
        assert!(syn
            .definition(spans(s, 0, "A")[0], "A", "<init>", "method")
            .is_none());
        let ctor = syn
            .definition(spans(s, 2, "A")[0], "A", "<init>", "method")
            .unwrap();
        assert_ne!(a, ctor);
        assert!(d(2, "A", "method").is_none());
        for (row, name, kind) in [
            (1, "x", "term"),
            (1, "y", "term"),
            (5, "Nested", "type"),
            (6, "local", "method"),
            (8, "I", "type"),
            (8, "pay", "method"),
            (9, "E", "type"),
            (9, "OK", "term"),
            (9, "WAIT", "term"),
        ] {
            assert!(d(row, name, kind).is_some(), "{name} at {row}");
        }
        assert!(d(1, "x", "method").is_none());
        let p1 = d(3, "pay", "method").unwrap();
        let p2 = d(4, "pay", "method").unwrap();
        assert_ne!(p1, p2);
        let recursive = spans(s, 3, "pay")[1];
        assert!(syn.definition(recursive, "pay", "pay", "method").is_none());
        assert!(d(6, "Local", "type").is_none());
        let sites = spans(s, 10, "twice");
        // Actual compiler/publication supports two same-line overloads when
        // their exact full graph rows have distinct identities. Raw extraction
        // or an incomplete canonical group cannot establish that fact.
        let first_twice = syn
            .definition(sites[0], "twice", "twice", "method")
            .unwrap();
        let second_twice = syn
            .definition(sites[1], "twice", "twice", "method")
            .unwrap();
        assert_ne!(first_twice, second_twice);
        let raw = cg_extract::extract_raw("A.java", s, "java").unwrap();
        let mut incomplete = f.clone();
        incomplete.nodes.retain(|n| n.id != second_twice);
        for bad in [&raw, &incomplete] {
            let syn = inspect(bad, s);
            for &site in &sites {
                assert!(syn.definition(site, "twice", "twice", "method").is_none());
            }
        }
        // Duplicate an existing graph ID at another independently anchored
        // declaration. It cannot be made unique by coordinate matching alone.
        let mut duplicate = f.clone();
        let first = f.nodes.iter().find(|n| n.id == p1).unwrap().clone();
        let second = duplicate.nodes.iter_mut().find(|n| n.id == p2).unwrap();
        second.id = first.id.clone();
        let bad = inspect(&duplicate, s);
        assert!(bad
            .definition(spans(s, 3, "pay")[0], "pay", "pay", "method")
            .is_none());
        assert!(bad
            .definition(spans(s, 4, "pay")[0], "pay", "pay", "method")
            .is_none());
        assert!(bad
            .definition(spans(s, 0, "A")[0], "A", "A", "type")
            .is_some());
        // Duplicate the original row at the exact same coordinate.
        duplicate = f.clone();
        let mut malformed = first.clone();
        malformed.id.push_str("-competing");
        malformed.end_line = u32::MAX;
        duplicate.nodes.push(malformed);
        assert!(inspect(&duplicate, s)
            .definition(spans(s, 3, "pay")[0], "pay", "pay", "method")
            .is_none());
        duplicate = f.clone();
        duplicate.nodes.push(first);
        assert!(inspect(&duplicate, s)
            .definition(spans(s, 3, "pay")[0], "pay", "pay", "method")
            .is_none());
    }

    #[test]
    fn exact_java_invocation_not_method_reference_field_or_constructor() {
        let s = "class A { int pay(int n){return n;}\n int f(A a){return a.pay(a.x);}\n Object held(A a){return a::pay;}\n int g(){return new A().pay(2);}\n int u(A a){String t=\"💡\";return a.pay(t.length());}\n}";
        let f = cg_extract::extract("A.java", s, "java").unwrap();
        let syn = inspect(&f, s);
        assert!(syn
            .definition(spans(s, 0, "A")[0], "A", "A", "type")
            .is_some());
        for row in [1, 3, 4] {
            let p = spans(s, row, "pay")[0];
            assert!(syn.invoked(p, "pay", "pay", "method"));
            assert!(!syn.invoked(p, "pay", "pay", "term"));
            assert!(!syn.invoked(p, "pay", "other", "method"));
        }
        assert!(!syn.invoked(spans(s, 2, "pay")[0], "pay", "pay", "method"));
        assert!(!syn.invoked(spans(s, 1, "x")[0], "x", "x", "method"));
        assert!(!syn.invoked(spans(s, 3, "A")[0], "A", "<init>", "method"));
        assert!(!syn.invoked(spans(s, 0, "pay")[0], "pay", "pay", "method"));
        for bad in [
            "class A { int broken( }",
            r"class A { int p\u0061y(){return 1;} }",
        ] {
            let bad = inspect(&f, bad);
            assert!(bad.names.is_empty() && bad.calls.is_empty());
        }
    }
}
