use super::*;
use crate::wire::{Multi, Occurrence, Relation, Single, Symbol, TypedRange};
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
        assert_eq!(bare(s), e, "{s}")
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
