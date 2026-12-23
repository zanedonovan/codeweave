use super::*;
#[test]
fn package_header_requires_real_keyword_and_identifier_before_resolving_owners() {
    for (source, want) in [
        (
            "\u{feff}//go:build arm64\n /* package other */ package нақты_2\n",
            Some("нақты_2"),
        ),
        ("/* unterminated package fake", None),
        ("//package fake", None),
        ("packagefoo", None),
        ("package 7bad", None),
        ("package \n", None),
        ("package ;", None),
        ("package _ok", Some("_ok")),
    ] {
        assert_eq!(go_package(source), want, "{source}");
    }
}
#[test]
fn candidate_module_paths_do_not_escape_crate_roots_or_invent_python_source_roots() {
    for (lang, path, spec, yes, no) in [
        (
            "python",
            "apps/sim/src/one/c.py",
            "api.h",
            vec![
                "api/h.py",
                "apps/sim/src/api/h.py",
                "apps/sim/src/api/h/__init__.py",
            ],
            vec!["apps/api/h.py"],
        ),
        (
            "python",
            "apps/notsrc/one/c.py",
            "api",
            vec!["api.py"],
            vec!["apps/not/src/api.py", "apps/notsrc/api.py"],
        ),
        (
            "python",
            "pkg/widgets/c.py",
            "..views",
            vec!["pkg/views.py"],
            vec!["pkg/widgets/views.py"],
        ),
        (
            "rust",
            "packages/svc/src/core/net.rs",
            "super::super::types",
            vec!["packages/svc/src/types.rs"],
            vec!["packages/svc/types.rs"],
        ),
        (
            "rust",
            "packages/svc/src/lib.rs",
            "crate::outer",
            vec!["packages/svc/src/outer.rs", "packages/svc/src/outer/mod.rs"],
            vec!["src/outer.rs"],
        ),
        (
            "rust",
            "packages/svc/src/io.rs",
            "self::reader",
            vec!["packages/svc/src/io/reader.rs"],
            vec!["packages/svc/src/reader.rs"],
        ),
        (
            "typescript",
            "web/dir/main.ts",
            "./read.js",
            vec!["web/dir/read.ts", "web/dir/read.tsx"],
            vec!["read.ts"],
        ),
    ] {
        let f = GraphFile {
            path: path.into(),
            language: lang.into(),
            ..Default::default()
        };
        let got = module_paths(&f, spec);
        for e in yes {
            assert!(got.iter().any(|s| s == e), "{path} {spec}: {got:?}");
        }
        for e in no {
            assert!(!got.iter().any(|s| s == e), "{path} {spec}: {got:?}");
        }
    }
    for (lang, path, spec) in [
        ("python", "main.py", "..outside"),
        ("rust", "project/src/lib.rs", "super::decoy"),
        ("rust", "project/src/a.rs", "super::super::decoy"),
        ("rust", "project/src/util.rs", "crate::a::super::decoy"),
        ("rust", "src/lib.rs", "foreign::a"),
        ("rust", "src/lib.rs", "crate::@@"),
        ("javascript", "a/b.js", "external"),
        ("go", "p.go", "guessed"),
    ] {
        assert!(
            module_paths(
                &GraphFile {
                    path: path.into(),
                    language: lang.into(),
                    ..Default::default()
                },
                spec
            )
            .is_empty(),
            "{path} {spec}"
        );
    }
}

#[test]
fn same_site_callback_and_ordinary_reference_keep_distinct_evidence_and_residuals() {
    let n = |kind: &str, name: &str| Node {
        id: name.into(),
        name: name.into(),
        qualified_name: name.into(),
        kind: kind.into(),
        file_path: "x.c".into(),
        language: "c".into(),
        ..Default::default()
    };
    let raw = |kind: &str, name: &str, tag: &str| Reference {
        from_node_id: "use_it".into(),
        reference_kind: kind.into(),
        reference_name: name.into(),
        candidates: vec![tag.into()],
        line: 1,
        column: 14,
        ..Default::default()
    };
    let mut f = GraphFile {
        path: "x.c".into(),
        language: "c".into(),
        nodes: vec![
            n("file", "x.c"),
            n("function", "use_it"),
            n("function", "cb"),
        ],
        edges: ["use_it", "cb"]
            .iter()
            .map(|name| Edge {
                source: "x.c".into(),
                target: (*name).into(),
                kind: "contains".into(),
                ..Default::default()
            })
            .collect(),
        references: vec![
            raw("references", "cb", "ordinary"),
            raw("function_ref", "cb", "a"),
            raw("function_ref", "cb", "b"),
            raw("function_ref", "unknown", "a"),
        ],
        ..Default::default()
    };
    let (mut output, attempted) = resolve(
        std::slice::from_ref(&f),
        &Default::default(),
        &Default::default(),
        &GoModules(Default::default()),
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
    );
    let edges = output.pop().unwrap();
    assert_eq!(attempted, 4);
    assert_eq!(edges.len(), 3);
    assert_eq!(
        edges.iter().filter(|e| e.metadata["fnRef"] == true).count(),
        2
    );
    drain_callbacks(&mut f, &edges);
    assert_eq!(
        f.references,
        vec![
            raw("references", "cb", "ordinary"),
            raw("function_ref", "unknown", "a")
        ]
    );
}
