use super::*;
use crate::wire::{Multi, Occurrence, Relation, Single, Symbol, TypedRange};
use std::fs;
use std::path::Path;
use tempfile::tempdir;
const A: &str = "scip-test repo project v1 A#";
const B: &str = "scip-test repo project v1 B#";
const F: &str = "scip-test repo project v1 f().";
fn doc(path: &str) -> Document {
    Document {
        path: path.to_string(),
        ..Default::default()
    }
}
fn write(path: &Path, docs: Vec<Document>) {
    fs::write(path, Index { docs }.encode_to_vec()).unwrap()
}
#[test]
fn artifact_directory_dedup_validation_and_conflict_rejection() {
    let d = tempdir().unwrap();
    let nested = d.path().join("nested");
    fs::create_dir(&nested).unwrap();
    let p = d.path().join("a.scip");
    let q = nested.join("b.scip");
    write(&p, vec![doc("api.rs")]);
    write(&q, vec![doc("api.rs"), doc("lib.rs")]);
    fs::write(nested.join("notes.txt"), "ignore").unwrap();
    assert_eq!(load(&[d.path().into(), p.clone()]).unwrap().len(), 2);
    let mut other = doc("api.rs");
    other.encoding = 1;
    write(&q, vec![other]);
    assert!(load(&[d.path().into()]).is_err());
    for b in [
        vec![],
        vec![0xff, 255],
        Index { docs: vec![] }.encode_to_vec(),
    ] {
        fs::write(&p, b).unwrap();
        assert!(load(&[p.clone()]).is_err());
    }
    for bad in [
        "",
        "a//b",
        "../x",
        "/a",
        "a/./b",
        "a\\b",
        "C:/root",
        "bad\0name",
        &"x".repeat(4097),
    ] {
        write(&p, vec![doc(bad)]);
        assert!(load(&[p.clone()]).is_err(), "{bad}");
    }
    fs::remove_file(q).unwrap();
    assert!(load(&[nested]).is_err());
    assert!(load(&[d.path().join("missing")]).is_err());
    #[cfg(unix)]
    {
        let link = d.path().join("link");
        std::os::unix::fs::symlink(&p, &link).unwrap();
        assert!(load(&[link]).is_err());
    }
}
#[test]
fn document_suffix_only_if_unique_exact_wins_and_double_overlay_rejected() {
    let paths = ["a/src/lib.rs", "b/src/lib.rs", "src/a.rs"]
        .into_iter()
        .collect();
    let map = |names: &[&str]| names.iter().map(|p| (p.to_string(), doc(p))).collect();
    let (out, missing) = align(
        map(&["src/lib.rs", "a.rs", "a/src/lib.rs", "none.h"]),
        &paths,
    )
    .unwrap();
    assert_eq!(missing, 2);
    assert_eq!(
        out.keys().cloned().collect::<Vec<_>>(),
        ["a/src/lib.rs", "src/a.rs"]
    );
    assert!(align(map(&["a.rs", "src/a.rs"]), &paths).is_err());
}
#[test]
fn unicode_columns_distinguish_surrogate_codepoint_utf8_and_missing_encoding() {
    let s = "a💡ё"; // byte boundaries 0,1,5,7; UTF16 positions 0,1,3,4.
    for (enc, good, bad) in [
        (1, vec![(0, 0), (1, 1), (5, 5), (7, 7)], vec![-1, 2, 6, 8]),
        (2, vec![(0, 0), (1, 1), (3, 5), (4, 7)], vec![-1, 2, 5]),
        (3, vec![(0, 0), (1, 1), (2, 5), (3, 7)], vec![-1, 4]),
    ] {
        for (c, b) in good {
            assert_eq!(byte_column(s, c, enc).unwrap(), Some(b))
        }
        for c in bad {
            assert!(byte_column(s, c, enc).is_err())
        }
    }
    assert_eq!(byte_column(s, 1, 0).unwrap(), None);
    assert_eq!(byte_column("abc", 3, 0).unwrap(), Some(3));
    assert!(byte_column(s, 1, 9).is_err());
}
#[test]
fn typed_range_supersedes_legacy_multiline_and_invalid_arity() {
    let mut o = Occurrence::default();
    for (range, expected) in [
        (vec![1, 2, 3], Some((1, 2, 1, 3))),
        (vec![1, 2, 3, 4], Some((1, 2, 3, 4))),
        (vec![], None),
        (vec![1, 2], None),
    ] {
        o.range = range;
        assert_eq!(o.span(), expected);
    }
    o.range = vec![99, 99, 100];
    o.typed = Some(TypedRange::Single(Single {
        line: 3,
        start: 2,
        end: 4,
    }));
    assert_eq!(o.span(), Some((3, 2, 3, 4)));
    o.typed = Some(TypedRange::Multi(Multi {
        line: 3,
        start: 2,
        endline: 4,
        end: 1,
    }));
    assert_eq!(o.span(), Some((3, 2, 4, 1)));
}
#[test]
fn literal_descriptor_and_interval_ambiguity() {
    for (s, e) in [
        (A, Some("A")),
        (F, Some("f")),
        (
            "scip-test repo p v1 dir/X#`method name`().",
            Some("method name"),
        ),
        ("scip-test repo p v1 field.", Some("field")),
        ("local 1", None),
        ("oops", None),
        ("scip-test repo p v1 bad)", None),
        ("scip-test repo p v1 `bad`suffix)", None),
    ] {
        assert_eq!(bare(s).as_deref(), e, "{s}")
    }
    let n = |id: &str, sc, ec| Node {
        id: id.into(),
        start_line: 1,
        end_line: 1,
        start_column: sc,
        end_column: ec,
        ..Default::default()
    };
    let xs = vec![n("outer", 0, 10), n("x", 2, 4), n("y", 2, 4)];
    assert!(inner(xs.iter(), Pos(1, 2)).is_none());
    assert_eq!(inner(xs[..2].iter(), Pos(1, 3)).unwrap().id, "x");
    assert_eq!(inner(xs.iter(), Pos(1, 4)).unwrap().id, "outer");
    assert!(inner(xs.iter(), Pos(1, 10)).is_none());
}
fn all(s: &str) -> GraphFile {
    cg_extract::extract("x.py", s, "python")
        .map(|mut f| {
            f.source = Some(s.into());
            f
        })
        .unwrap()
}
fn occ(name: &str, l: i32, c: i32, end: i32, roles: i32) -> Occurrence {
    Occurrence {
        symbol: name.into(),
        range: vec![l, c, end],
        roles,
        ..Default::default()
    }
}
#[test]
fn source_and_invalid_position_fail_closed_while_unspecified_unicode_skips() {
    let src = "def f():\n    return '💡'\n";
    let f = all(src);
    let run = |f: GraphFile, d: Document| {
        apply(
            &mut [f],
            &[(String::from("x.py"), d)].into_iter().collect(),
            None,
            0,
        )
    };
    let mut d = doc("x.py");
    d.text = "def from_other_commit(): pass".into();
    assert!(run(f.clone(), d).is_err());
    let mut no_source = f.clone();
    no_source.source = None;
    assert!(run(no_source, doc("x.py")).is_err());
    for range in [
        vec![],
        vec![-1, 0, 1],
        vec![0, 0, -1],
        vec![0, 9, 1],
        vec![99, 0, 1],
        vec![0, 0, 99, 1],
        vec![0, 0, 999],
    ] {
        let mut d = doc("x.py");
        d.occurrences = vec![Occurrence {
            range,
            symbol: F.into(),
            ..Default::default()
        }];
        assert!(run(f.clone(), d).is_err());
    }
    let mut d = doc("x.py");
    d.occurrences = vec![
        occ(F, 1, 1, 2, 0),
        occ(F, 0, 4, 5, 1),
        occ("scip-test repo project v1 missing().", 0, 1, 2, 1),
        occ("local 1", 1, 5, 7, 0),
    ];
    let stats = run(f, d).unwrap();
    assert_eq!((stats.definitions, stats.unmatched), (1, 2));
}
#[test]
fn overrides_vs_extends_and_ignored_nonimplementation_relationships() {
    let src = "class A: pass\nclass B: pass\ndef f(): pass\n";
    let mut f = vec![all(src)];
    let mut d = doc("x.py");
    d.encoding = 2;
    d.occurrences = vec![occ(A, 0, 6, 7, 1), occ(B, 1, 6, 7, 1), occ(F, 2, 4, 5, 1)];
    d.symbols = vec![
        Symbol {
            symbol: B.into(),
            relations: vec![
                Relation {
                    symbol: A.into(),
                    implementation: true,
                },
                Relation {
                    symbol: F.into(),
                    implementation: false,
                },
                Relation {
                    symbol: "local 1".into(),
                    implementation: true,
                },
            ],
        },
        Symbol {
            symbol: F.into(),
            relations: vec![Relation {
                symbol: "scip-test repo project v1 parent().".into(),
                implementation: true,
            }],
        },
        Symbol {
            symbol: "scip-test repo project v1 ghost#".into(),
            ..Default::default()
        },
    ];
    let stats = apply(
        &mut f,
        &[(String::from("x.py"), d)].into_iter().collect(),
        None,
        0,
    )
    .unwrap();
    assert_eq!(stats.relationships, 2);
    assert_eq!(stats.definitions, 3);
    let rels = f[0]
        .references
        .iter()
        .map(|r| r.reference_kind.as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(rels, ["extends", "overrides"].into_iter().collect());
}

#[test]
fn conflicting_compiler_identities_do_not_pin_nodes_and_roles_do_not_invent_calls() {
    let source = "def f():\n    obj.f()\n    return f\n";
    let mut files = vec![all(source)];
    let mut d = doc("x.py");
    d.encoding = 2;
    let other = "scip-test repo another v1 f().";
    d.occurrences = vec![
        occ(F, 0, 4, 5, 1),
        occ(other, 0, 4, 5, 1),
        occ(F, 1, 8, 9, 2),
        occ(F, 2, 11, 12, 0),
    ];
    let stats = apply(
        &mut files,
        &[("x.py".into(), d)].into_iter().collect(),
        None,
        0,
    )
    .unwrap();
    assert_eq!(
        (stats.definitions, stats.unmatched, stats.references),
        (0, 2, 2)
    );
    assert!(files[0].nodes.iter().all(|n| n.scip_symbol.is_none()));
    assert_eq!(
        files[0]
            .references
            .iter()
            .map(|r| (r.line, r.column, &r.reference_kind[..]))
            .collect::<Vec<_>>(),
        [(2, 8, "imports"), (3, 11, "references")]
    );
}
#[test]
fn compiler_relationship_distinguishes_known_interface_from_ambiguous_descriptor_kind() {
    let source = "interface A {}\nclass B {}\n";
    let mut f = cg_extract::extract("shape.ts", source, "typescript").unwrap();
    f.source = Some(source.into());
    let mut d = doc("shape.ts");
    d.text = source.into();
    d.encoding = 2;
    d.occurrences = vec![occ(A, 0, 10, 11, 1), occ(B, 1, 6, 7, 1)];
    d.symbols = vec![Symbol {
        symbol: B.into(),
        relations: vec![Relation {
            symbol: A.into(),
            implementation: true,
        }],
    }];
    let docs: Docs = [("shape.ts".into(), d)].into_iter().collect();
    for with_ambiguous_kind in [false, true] {
        let mut group_docs = docs.clone();
        let mut files = vec![f.clone()];
        if with_ambiguous_kind {
            let mut other = all("class A: pass\n");
            other.path = "other.py".into();
            let mut other_doc = doc("other.py");
            other_doc.encoding = 2;
            other_doc.occurrences = vec![occ(A, 0, 6, 7, 1)];
            group_docs.insert("other.py".into(), other_doc);
            files.push(other);
        }
        let r = apply(&mut files, &group_docs, None, 0).unwrap();
        if with_ambiguous_kind {
            assert_eq!((r.definitions, r.relationships, r.unmatched), (3, 0, 1));
            assert!(files[0].references.is_empty());
            continue;
        }
        assert_eq!((r.definitions, r.relationships), (2, 1));
        let rel = &files[0].references[0];
        assert_eq!(rel.reference_kind, "implements");
        assert_eq!(rel.scip_symbol.as_deref(), Some(A));
        assert_eq!(
            files[0]
                .nodes
                .iter()
                .find(|n| n.id == rel.from_node_id)
                .unwrap()
                .name,
            "B"
        );
    }
}
#[test]
fn changed_body_with_identical_unembedded_occurrences_refuses_stale_orphaned_identity() {
    let source = "def f(): return 'one'\n";
    let changed = "def f(): return 'two'\n";
    let mut original = all(source);
    original.content_hash = "version-one".into();
    let mut d = doc("x.py");
    d.encoding = 2;
    d.occurrences = vec![occ(F, 0, 4, 5, 1)];
    let docs = [("x.py".into(), d.clone())].into_iter().collect();
    let mut files = vec![original];
    apply(&mut files, &docs, None, 0).unwrap();
    let prior = Snapshot {
        repo: "r".into(),
        files,
        ..Default::default()
    };
    let mut edited = all(changed);
    edited.content_hash = "version-two".into();
    let mut next = vec![edited.clone()];
    assert!(apply(&mut next, &docs, Some(&prior), 0).is_err());
    d.text = changed.into();
    let fresh = [("x.py".into(), d)].into_iter().collect();
    let mut next = vec![edited];
    assert_eq!(
        apply(&mut next, &fresh, Some(&prior), 0)
            .unwrap()
            .definitions,
        1
    );
}
#[test]
fn rust_repeated_spelling_in_body_is_not_a_definition() {
    let s = "struct Store;\nimpl Store {\n  fn put(&self){ self.put(); let _ = \"put\"; }\n}\n";
    let f = cg_extract::extract("src/lib.rs", s, "rust").unwrap();
    let defs = rust_names::declarations(&f, s);
    let line = s.lines().nth(2).unwrap();
    let offsets: Vec<_> = line.match_indices("put").map(|v| v.0).collect();
    assert_eq!(offsets.len(), 3);
    for (i, col) in offsets.iter().copied().enumerate() {
        assert_eq!(defs.contains_key(&(2, col, col + 3)), i == 0)
    }
}

#[test]
fn python_shifted_definition_range_does_not_bind_same_spelled_recursive_use() {
    // Distinct exact producer identity and synthetic range change. In particular
    // a shifted definition must not inherit the recursive caller's body span.
    let src = "def f(x): return (f)(x) if x else 0\r\n";
    let at = |s: &str| {
        s.match_indices("f")
            .map(|(c, _)| c as i32)
            .collect::<Vec<_>>()
    };
    let positions = at(src);
    let definition = positions[1]; // "def" also contains f
    let invocation = positions[2];
    let actual = "scip-python python p 1 x/f().";
    let mut d = doc("x.py");
    d.text = src.into();
    d.encoding = 1;
    d.occurrences = vec![
        occ(actual, 0, definition, definition + 1, 1),
        occ(actual, 0, invocation, invocation + 1, 0),
    ];
    let run = |d: Document| {
        let mut f = vec![all(src)];
        let stats = apply(&mut f, &[("x.py".into(), d)].into_iter().collect(), None, 0).unwrap();
        (f.pop().unwrap(), stats)
    };
    let (g, stats) = run(d.clone());
    assert_eq!(stats.definitions, 1);
    assert_eq!(
        g.nodes
            .iter()
            .find(|n| n.name == "f")
            .unwrap()
            .scip_symbol
            .as_deref(),
        Some(actual)
    );
    assert_eq!(g.references.len(), 1);
    assert_eq!(g.references[0].reference_kind, "calls");
    assert_eq!(g.references[0].scip_symbol.as_deref(), Some(actual));

    // Genuine scip-python reports the whole (f) range for this call.
    let mut wrapped = d.clone();
    wrapped.occurrences[1] = occ(actual, 0, invocation - 1, invocation + 2, 0);
    let (wrapped, _) = run(wrapped);
    assert_eq!(wrapped.references[0].reference_kind, "calls");

    d.occurrences[0] = occ(actual, 0, invocation, invocation + 1, 1);
    let (g, stats) = run(d.clone());
    assert_eq!((stats.definitions, stats.unmatched), (0, 1));
    assert!(g.nodes.iter().all(|n| n.scip_symbol.is_none()));
    assert_eq!(g.references[0].reference_kind, "calls");

    // Import roles remain authoritative even at an invocation-shaped site.
    d.occurrences[1].roles = 2;
    let (g, _) = run(d);
    assert_eq!(g.references[0].reference_kind, "imports");
}

#[test]
fn go_shifted_definition_range_and_descriptor_kind_cannot_bind() {
    // All ranges in this test are authored counterfactuals, not emitted
    // producer evidence. The separate workflow test uses real scip-go.
    let src = "package p\nfunc Pay(x int) int { return Pay(x) }\n";
    let at = src
        .lines()
        .nth(1)
        .unwrap()
        .match_indices("Pay")
        .map(|(c, _)| c as i32)
        .collect::<Vec<_>>();
    let sym = "scip-go gomod example.invalid/p v1 p/Pay().";
    let mut d = doc("x.go");
    d.text = src.into();
    d.encoding = 1;
    d.occurrences = vec![
        occ(sym, 1, at[0], at[0] + 3, 1),
        occ(sym, 1, at[1], at[1] + 3, 0),
    ];
    let run = |d: Document| {
        let mut f = cg_extract::extract("x.go", src, "go").unwrap();
        f.source = Some(src.into());
        let mut files = vec![f];
        let stats = apply(
            &mut files,
            &[("x.go".into(), d)].into_iter().collect(),
            None,
            0,
        )
        .unwrap();
        (files.pop().unwrap(), stats)
    };
    let (g, stats) = run(d.clone());
    assert_eq!(stats.definitions, 1);
    assert_eq!(
        g.nodes
            .iter()
            .find(|n| n.name == "Pay")
            .unwrap()
            .scip_symbol
            .as_deref(),
        Some(sym)
    );
    assert_eq!(g.references.len(), 1);
    assert_eq!(g.references[0].reference_kind, "calls");
    assert_eq!(g.references[0].scip_symbol.as_deref(), Some(sym));
    for wrong in [
        occ(sym, 1, at[1], at[1] + 3, 1),
        occ(
            "scip-go gomod example.invalid/p v1 p/Pay#",
            1,
            at[0],
            at[0] + 3,
            1,
        ),
        occ(sym, 1, at[0], at[0] + 2, 1),
        occ(
            "scip-go gomod example.invalid/p v1 p/Other().",
            1,
            at[0],
            at[0] + 3,
            1,
        ),
    ] {
        d.occurrences[0] = wrong;
        let (g, stats) = run(d.clone());
        assert_eq!((stats.definitions, stats.unmatched), (0, 1));
        assert!(g.nodes.iter().all(|n| n.scip_symbol.is_none()));
        assert_eq!(g.references[0].reference_kind, "calls");
    }
    d.occurrences[0] = occ("local 1", 1, at[0], at[0] + 3, 1);
    d.occurrences[1].roles = 2;
    let (g, stats) = run(d.clone());
    assert_eq!(stats.definitions, 0);
    assert_eq!(g.references[0].reference_kind, "imports");
    d.occurrences[1] = occ(
        "scip-go gomod example.invalid/p v1 p/Pay.",
        1,
        at[1],
        at[1] + 3,
        0,
    );
    let (g, _) = run(d);
    assert_eq!(g.references[0].reference_kind, "references");
}

#[test]
fn java_overlay_requires_actual_source_names_and_terminal_invocation() {
    // Deliberately authored counterfactual wire occurrences exercise the
    // exact source gate; the separate authenticated compiler fixture covers
    // actual plugin identities and source ranges.
    let source = "class A {\n A() {}\n int pay(int n){return n==0?1:pay(n-1);}\n int f(A a){return a.pay(2);}\n Object held(A a){return a::pay;}\n int construct(){return new A().pay(2);}\n}\n";
    let make = |row: usize, token: &str, occurrence: usize, suffix: &str, roles| {
        let start = source
            .lines()
            .nth(row)
            .unwrap()
            .match_indices(token)
            .nth(occurrence)
            .unwrap()
            .0;
        Occurrence {
            range: vec![row as i32, start as i32, (start + token.len()) as i32],
            roles,
            symbol: format!("scip-java maven . . A#{suffix}"),
            ..Default::default()
        }
    };
    let raw = cg_extract::extract("A.java", source, "java").unwrap();
    let mut f = raw.clone();
    f.source = Some(source.into());
    let mut d = doc("A.java");
    d.occurrences = vec![
        // implicit constructor at type name, mismatched terminal term and
        // shifted definition at the body use cannot attach to pay.
        make(0, "A", 0, "`<init>`().", 1),
        make(1, "A", 0, "`<init>`().", 1),
        make(2, "pay", 0, "pay.", 1),
        make(2, "pay", 1, "pay().", 1),
        make(3, "pay", 0, "pay().", 0),
        make(3, "pay", 0, "pay(+9).", 2),
        make(3, "pay", 0, "pay.", 0),
        make(4, "pay", 0, "pay().", 0),
        make(5, "A", 0, "`<init>`().", 0),
        make(5, "pay", 0, "pay().", 0),
    ];
    let run = |f: &mut GraphFile, d: Document| {
        apply(
            std::slice::from_mut(f),
            &BTreeMap::from([(d.path.clone(), d)]),
            None,
            0,
        )
        .unwrap()
    };
    let stats = run(&mut f, d.clone());
    assert_eq!(stats.definitions, 1);
    let ctor = f
        .nodes
        .iter()
        .find(|n| n.name == "A" && n.kind == "method")
        .unwrap();
    assert_eq!(
        ctor.scip_symbol.as_deref(),
        Some("scip-java maven . . A#`<init>`().")
    );
    assert!(f
        .nodes
        .iter()
        .find(|n| n.name == "pay" && n.kind == "method")
        .unwrap()
        .scip_symbol
        .is_none());
    let at = |owner: &str, kind: &str, symbol: &str| {
        let n = f
            .nodes
            .iter()
            .find(|n| n.name == owner && n.kind == "method")
            .unwrap();
        f.references.iter().any(|r| {
            r.from_node_id == n.id
                && r.reference_kind == kind
                && r.scip_symbol.as_deref() == Some(symbol)
        })
    };
    assert!(at("f", "calls", "scip-java maven . . A#pay()."));
    assert!(at("f", "imports", "scip-java maven . . A#pay(+9)."));
    assert!(at("f", "references", "scip-java maven . . A#pay."));
    assert!(at("held", "references", "scip-java maven . . A#pay()."));
    assert!(!at("held", "calls", "scip-java maven . . A#pay()."));
    assert!(at(
        "construct",
        "references",
        "scip-java maven . . A#`<init>`()."
    ));
    let mut good = raw;
    good.source = Some(source.into());
    d.occurrences = vec![make(2, "pay", 0, "pay().", 1)];
    assert_eq!(run(&mut good, d).definitions, 1);
}
