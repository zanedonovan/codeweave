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
