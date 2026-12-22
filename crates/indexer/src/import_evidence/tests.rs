use super::*;

fn edges(files: &[(&str, &str, &str)], covered: &[&str]) -> Vec<Edge> {
    let mut b = Bridge::default();
    for &(p, lang, src) in files {
        let f = cg_extract::extract(p, src, lang).unwrap();
        b.scan(&f, src)
    }
    b.apply(&covered.iter().copied().collect())
        .into_values()
        .flatten()
        .collect()
}
#[test]
fn explicit_python_sibling_requires_inert_unique_package_and_preserves_alias_owner() {
    let src = "from . import sibling as local\nregistry = [local.value]\n";
    let files = [
        ("pkg/__init__.py", "python", "# comment\npass\n"),
        ("pkg/u.py", "python", src),
        ("pkg/sibling.py", "python", "from missing import value\n"),
        ("decoy/sibling.py", "python", "pass\n"),
    ];
    let yes = edges(&files, &[]);
    assert_eq!(yes.len(), 1);
    assert_eq!(
        (&yes[0].kind, yes[0].target.as_str(), yes[0].column),
        (&"imports".into(), "file:pkg/sibling.py", Some(25))
    );
    assert_eq!(yes[0].metadata["runtimeVerified"], false);
    for cover in [files[0].0, files[1].0, files[2].0] {
        assert!(edges(&files, &[cover]).is_empty());
    }
    for init in [
        "sibling = 3\n",
        "from other import sibling\n",
        "def __getattr__(name): return 3\n",
    ] {
        let mut f = files;
        f[0].2 = init;
        assert!(edges(&f, &[]).is_empty());
    }
    for source in [
        "from sibling import value\n",
        "from . import *\n",
        "from .unknown import sibling\n",
    ] {
        let mut f = files;
        f[1].2 = source;
        assert!(edges(&f, &[]).is_empty());
    }
    let mut amb = files.to_vec();
    amb.push(("pkg/sibling/__init__.py", "python", ""));
    assert!(edges(&amb, &[]).is_empty());
}
#[test]
fn annotation_needs_unique_real_same_package_declaration_and_a_genuine_use() {
    let files = [
        (
            "p/U.java",
            "java",
            "package p;\n/* 💡 */ @Ann class U { @Ann int item; @Ann void work() {} }",
        ),
        ("p/Ann.java", "java", "package p;\npublic @interface Ann {}"),
        ("q/Ann.java", "java", "package q;\npublic @interface Ann {}"),
    ];
    let yes = edges(&files, &[]);
    assert_eq!(yes.len(), 3);
    assert!(yes
        .iter()
        .all(|e| e.kind == "decorates" && e.metadata["runtimeVerified"] == false));
    assert_eq!(yes[0].column, Some(9));
    for covered in [files[0].0, files[1].0] {
        assert!(edges(&files, &[covered]).is_empty());
    }
    for control in [
        "package p; import q.Ann; @Ann class U {}",
        "package p; class Base {} @Ann class U extends Base {}",
        "package p; class U { @interface Ann{} @Ann int value; }",
        "package q; @Ann class U {}",
        "package p; class U { String example=\"@Ann\"; }",
    ] {
        let mut f = files;
        f[0].2 = control;
        assert!(edges(&f, &[]).is_empty(), "{control}");
    }
    let mut wrong = files;
    wrong[1].2 = "package p; public interface Ann {}";
    assert!(edges(&wrong, &[]).is_empty());
    let mut ambiguous = files.to_vec();
    ambiguous.push((
        "other/Ann.java",
        "java",
        "package p; public @interface Ann {}",
    ));
    assert!(edges(&ambiguous, &[]).is_empty());
}
#[test]
fn pointer_type_reference_is_not_a_call_and_requires_one_eligible_named_type() {
    let consumer = "package sample\nfunc use(v *Base) { _ = (*Wrapped)(v) }\n";
    let files = [
        ("pkg/use.go", "go", consumer),
        (
            "pkg/types.go",
            "go",
            "package sample\ntype Base struct{ N int }\ntype Wrapped struct{ N int }\n",
        ),
        (
            "other/types.go",
            "go",
            "package sample\ntype Wrapped struct{}\n",
        ),
    ];
    let yes = edges(&files, &[]);
    assert_eq!(yes.len(), 1);
    assert_eq!(yes[0].kind, "references");
    assert_eq!(yes[0].metadata["runtimeVerified"], false);
    for c in [files[0].0, files[1].0] {
        assert!(edges(&files, &[c]).is_empty());
    }
    for src in [
        "package sample\nfunc use(Wrapped *func(*int), v *int){ (*Wrapped)(v) }\n",
        "package sample\nimport . \"elsewhere\"\nfunc use(v *Base){_=(*Wrapped)(v)}\n",
        "package other\nfunc use(v *Base){_=(*Wrapped)(v)}\n",
        "package sample\nfunc f(v *Base){_ = Wrapped(v)}\n",
    ] {
        let mut r = files;
        r[0].2 = src;
        assert!(edges(&r, &[]).is_empty(), "{src}");
    }
    let mut tagged = files;
    tagged[1].2 = "//go:build linux\n\npackage sample\ntype Wrapped struct{}\n";
    assert!(edges(&tagged, &[]).is_empty());
    let mut test = files;
    test[1].0 = "pkg/pkg_test.go";
    assert!(edges(&test, &[]).is_empty());
    let mut duplicate = files.to_vec();
    duplicate.push(("pkg/noise.go", "go", "package sample\nvar Wrapped = 3\n"));
    assert!(edges(&duplicate, &[]).is_empty());
}

#[test]
fn quote_include_links_sibling_not_search_path_or_inactive_macro() {
    let files = [
        ("win/u.cpp", "cpp", "#include \"Cache.h\"\nint u;\n"),
        ("win/Cache.h", "c", "struct Cache {int n;};\n"),
        ("apple/Cache.h", "c", "struct Cache {int n;};\n"),
    ];
    let yes = edges(&files, &[]);
    assert_eq!(yes.len(), 1);
    let e = &yes[0];
    assert_eq!(
        (&e.source, &e.target),
        (&"file:win/u.cpp".into(), &"file:win/Cache.h".into())
    );
    assert_eq!(e.metadata["runtimeVerified"], false);
    assert_eq!(e.kind, "imports");
    for cover in [files[0].0, files[1].0] {
        assert!(edges(&files, &[cover]).is_empty());
    }
    for src in [
        "#include <Cache.h>\n",
        "#define NAME \"Cache.h\"\n#include NAME\n",
        "#if 0\n#include \"Cache.h\"\n#endif\n",
        "// #include \"Cache.h\"\n",
        "const char* s = R\"t(#include \"Cache.h\")t\";\n",
        "#include \"../Cache.h\"\n",
    ] {
        let mut f = files;
        f[0].2 = src;
        assert!(edges(&f, &[]).is_empty(), "{src}");
    }
    assert!(edges(&[files[0], files[2]], &[]).is_empty());
}
