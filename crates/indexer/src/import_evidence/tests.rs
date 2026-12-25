use super::*;

fn edges(files: &[(&str, &str, &str)], covered: &[&str]) -> Vec<Edge> {
    let mut b = Bridge::default();
    for &(p, lang, src) in files {
        let f = cg_extract::extract(p, src, lang).unwrap();
        b.scan(&f, src)
    }
    if files
        .iter()
        .any(|(_, lang, _)| matches!(*lang, "c" | "cpp"))
    {
        // Header selection now observes physical competitors, not just indexed filenames.
        let checkout = tempfile::tempdir().unwrap();
        for &(name, _, body) in files {
            let path = checkout.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, body).unwrap();
        }
        let root =
            cap_std::fs::Dir::open_ambient_dir(checkout.path(), cap_std::ambient_authority())
                .unwrap();
        b.prepare_headers(&root, checkout.path());
    }
    b.apply(&covered.iter().copied().collect(), true)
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

#[test]
fn shared_header_pins_result_arguments_and_both_translation_units() {
    let decl = "#include <string>\nstd::string Name(const std::string&,int);\n";
    let def = "#include \"api.h\"\nauto Name(const std::string& p,int)->std::string{return p;}\n";
    let call = "#include \"api.h\"\nstd::string use(){/*💡*/return Name(\"db\",1);}\n";
    let links = |ds: &[(&str, &str, &str)], covered: &[&str]| {
        edges(ds, covered)
            .into_iter()
            .filter(|e| e.metadata["basis"] == "cpp-shared-header-free-function")
            .collect::<Vec<_>>()
    };
    let f = [
        ("api.h", "cpp", decl),
        ("impl.cc", "cpp", def),
        ("user.cpp", "cpp", call),
    ];
    let yes = links(&f, &[]);
    assert_eq!(yes.len(), 1);
    assert_eq!(
        yes[0].column,
        Some("std::string use(){/*💡*/return ".encode_utf16().count() as u32)
    );
    for (p, _, _) in f {
        assert!(links(&f, &[p]).is_empty());
    }
    for (i,s) in [
        (0,"#include <string>\nstd::string Name(const std::string&,int);\nstd::string Name(const std::string&);"),
        (0,"#include <string>\nstatic std::string Name(const std::string&,int);"),
        (0,"#include <string>\n#if FLAG\nstd::string Name(const std::string&,int);\n#endif"),
        (1,"#include <string>\nstd::string Name(const std::string& p,int){return p;}"),
        (1,"#include \"api.h\"\nint Name(const std::string& p,int){return 0;}"),
        (2,"#include <string>\nstd::string use(){return Name(\"db\",1);}"),
        (2,"#include \"api.h\"\nstd::string use(){auto Name=[](auto,auto){return \"no\";};return Name(\"db\",1);}"),
        (2,"#include \"api.h\"\nstd::string use(){return Name(\"db\",10000000000);}"),
    ] { let mut v=f;v[i].2=s;assert!(links(&v,&[]).is_empty(),"{s}");}
    let mut dup = f.to_vec();
    dup.push(("other.cc", "cpp", def));
    assert!(links(&dup, &[]).is_empty());
}

#[test]
fn scala_package_generic_heads_require_unique_visible_trait_and_exact_use() {
    let unit = "package demo\ntrait Cat[A]\n";
    let use_ = "package demo\nobject Use { def run[A](c: Cat[A]): Unit = () }\n";
    let f = [
        ("demo/Cat.scala", "scala", unit),
        ("demo/Use.scala", "scala", use_),
    ];
    let links = |f: &[(&str, &str, &str)], c: &[&str]| {
        edges(f, c)
            .into_iter()
            .filter(|e| e.metadata["basis"] == "scala-same-package-generic-trait")
            .collect::<Vec<_>>()
    };
    let yes = links(&f, &[]);
    assert_eq!(yes.len(), 1);
    assert_eq!(yes[0].kind, "references");
    for (p, _, _) in f {
        assert!(links(&f, &[p]).is_empty());
    }
    for control in [
        "package demo\nimport other.Cat\nobject Use { def run[A](c: Cat[A]): Unit = () }",
        "package q\nobject Use { def run[A](c: Cat[A]): Unit = () }",
        "package demo\nobject Use { type Cat[X] = List[X]; def run[A](c: Cat[A]): Unit = () }",
        "package demo\nobject Use extends Other { def run[A](c: Cat[A]): Unit = () }",
        "package demo\nobject Use { def run[A](c: Cat[A,A]): Unit = () }",
    ] {
        let mut v = f;
        v[1].2 = control;
        assert!(links(&v, &[]).is_empty(), "{control}");
    }
    let mut v = f.to_vec();
    v.push(("other-root/demo/D.scala", "scala", unit));
    assert!(links(&v, &[]).is_empty());
    assert!(links(&v, &["other-root/demo/D.scala"]).is_empty());
    v.pop();
    assert_eq!(links(&v, &[]).len(), 1);
    v.push(("demo/D.scala", "scala", unit));
    assert!(links(&v, &[]).is_empty());
}
#[test]
fn arkui_only_binds_same_receiver_local_extension_not_other_properties() {
    let s = "@Extend(Text) function titleStyle(size: number) {\n  .fontSize(size)\n}\n\n@Component\nstruct Home {\n  build() {\n    Column() {\n      Text(\"hello\")\n        .titleStyle(24)\n        .width(100)\n    }\n    .height(50)\n  }\n}\n";
    let count = |src: &str, covered: &[&str]| {
        edges(&[("p.ets", "arkts", src)], covered)
            .into_iter()
            .filter(|e| e.metadata["basis"] == "arkui-local-extend")
            .count()
    };
    assert_eq!(count(s, &[]), 1);
    for x in [
        s.replace("@Extend(Text)", "@Extend(Row)"),
        s.replace("titleStyle(24)", "titleStyle()"),
        s.replace("@Extend(Text)", "@Unknown(Text)")
            .replace(".fontSize(size)", "return;"),
        format!("{s}\nfunction Extend(){{}}"),
        format!("{s}\nfunction titleStyle(){{}}"),
        s.replace("struct Home", "struct Text"),
    ] {
        assert_eq!(count(&x, &[]), 0, "{x}");
    }
    assert_eq!(count(s, &["p.ets"]), 0);
}

fn primitive_links(files: &[(&str, &str, &str)], covered: &[&str]) -> Vec<Edge> {
    edges(files, covered)
        .into_iter()
        .filter(|e| e.metadata["basis"] == "c-family-shared-header-primitive-call")
        .collect()
}

const C_HEADER: &str = "#pragma once\nint Name(int);\nvoid Set(int);\n";
const C_IMPL: &str = "#include \"api.h\"\nint Name(int x){return x;}\nvoid Set(int x){(void)x;}\n";
const C_USER: &str =
    "#include \"api.h\"\nint use(void){return Name(7);}\nvoid run(void){Set(9);}\n";
const CPP_HEADER: &str = "#pragma once\nint Name(int);\n";
const CPP_IMPL: &str = "#include \"api.hpp\"\nint Name(int x){return x;}\n";
const CPP_USER: &str = "#include \"api.hpp\"\nint use(){return Name(7);}\n";

#[test]
fn shared_header_primitive_calls_keep_c_and_cpp_identities_separate() {
    let files = [
        ("c/api.h", "c", C_HEADER),
        ("c/impl.c", "c", C_IMPL),
        ("c/user.c", "c", C_USER),
        ("cpp/api.hpp", "cpp", CPP_HEADER),
        ("cpp/impl.cpp", "cpp", CPP_IMPL),
        ("cpp/user.cpp", "cpp", CPP_USER),
    ];
    let got = primitive_links(&files, &[]);
    assert_eq!(got.len(), 3);
    let node_id = |file: usize, name: &str| {
        let (path, lang, src) = files[file];
        cg_extract::extract(path, src, lang)
            .unwrap()
            .nodes
            .into_iter()
            .find(|n| n.kind == "function" && n.name == name)
            .unwrap()
            .id
    };
    for (from, caller, to, target, line, col) in [
        (2, "use", 1, "Name", 2, 21),
        (2, "run", 1, "Set", 3, 15),
        (5, "use", 4, "Name", 2, 17),
    ] {
        let source_id = node_id(from, caller);
        let target_id = node_id(to, target);
        let found = got
            .iter()
            .filter(|e| e.source == source_id && e.target == target_id)
            .collect::<Vec<_>>();
        let [edge] = found.as_slice() else {
            panic!("missing exact {caller}->{target}")
        };
        assert_eq!(
            (edge.kind.as_str(), edge.line, edge.column),
            ("calls", Some(line), Some(col))
        );
        assert_eq!(edge.provenance, "heuristic");
        assert_eq!(edge.metadata["runtimeVerified"], false);
    }
    for (i, (path, _, _)) in files.iter().enumerate() {
        assert_eq!(
            primitive_links(&files, &[*path]).len(),
            if i < 3 { 1 } else { 2 }
        );
    }
}

#[test]
fn shared_header_primitive_withholds_unproved_signatures_and_calls() {
    let files = [
        ("api.h", "c", "int Name(int);\n"),
        (
            "impl.c",
            "c",
            "#include \"api.h\"\nint Name(int x){return x;}\n",
        ),
        (
            "user.c",
            "c",
            "#include \"api.h\"\nint use(void){return Name(7);}\n",
        ),
    ];
    assert_eq!(primitive_links(&files, &[]).len(), 1);
    for (i, src) in [
        (0, "void Name(int);\n"),
        (0, "int Name(void);\n"),
        (0, "int Name();\n"),
        (0, "int Name(int*);\n"),
        (0, "int Name(int,...);\n"),
        (0, "static int Name(int);\n"),
        (0, "#if FLAG\nint Name(int);\n#endif\n"),
        (0, "int Name(int);\nint Name(int);\n"),
        (1, "int Name(int x){return x;}\n"),
        (1, "#include \"api.h\"\nvoid Name(int x){(void)x;}\n"),
        (1, "#include \"other.h\"\nint Name(int x){return x;}\n"),
        (2, "int use(void){return Name(7);}\n"),
        (2, "#include \"api.h\"\nint use(){return Name(7);}\n"),
        (2, "#include \"api.h\"\nint use(void){return Name(7,8);}\n"),
        (
            2,
            "#include \"api.h\"\nint use(void){return Name(2147483648);}\n",
        ),
        (2, "#include \"api.h\"\nint use(void){return Name(7.0);}\n"),
        (2, "#include \"api.h\"\nint use(void){return Name(-7);}\n"),
        (2, "#include \"api.h\"\nint use(int x){return Name(x);}\n"),
        (
            2,
            "#include \"api.h\"\nint use(void){int (*Name)(int)=0;return Name(7);}\n",
        ),
        (2, "#include \"api.h\"\nint use(void){return Name(7)+1;}\n"),
        (
            2,
            "#include \"api.h\"\nint use(void){return Name(Name(7));}\n",
        ),
        (2, "#include \"api.h\"\nvoid use(void){Name(7);}\n"),
    ] {
        let mut v = files;
        v[i].2 = src;
        assert!(primitive_links(&v, &[]).is_empty(), "{src}");
    }
    assert!(primitive_links(&files[1..], &[]).is_empty());
    let mut duplicates = files.to_vec();
    duplicates.push(("duplicate.c", "c", files[1].2));
    assert!(primitive_links(&duplicates, &[]).is_empty());
}

#[test]
fn shared_header_primitive_no_arguments_respect_dialect_and_exact_result() {
    let c = [
        ("api.h", "c", "int Value(void);\n"),
        (
            "impl.c",
            "c",
            "#include \"api.h\"\nint Value(void){return 1;}\n",
        ),
        (
            "user.c",
            "c",
            "#include \"api.h\"\nint use(void){/*💡*/return Value();}\n",
        ),
    ];
    let yes = primitive_links(&c, &[]);
    assert_eq!(yes.len(), 1);
    assert_eq!(
        yes[0].column,
        Some("int use(void){/*💡*/return ".encode_utf16().count() as u32)
    );
    let cpp = [
        ("api.hpp", "cpp", "int Value();\n"),
        (
            "impl.cpp",
            "cpp",
            "#include \"api.hpp\"\nint Value(){return 1;}\n",
        ),
        (
            "user.cpp",
            "cpp",
            "#include \"api.hpp\"\nint use(){return Value();}\n",
        ),
    ];
    assert_eq!(primitive_links(&cpp, &[]).len(), 1);
    let mut mixed = cpp;
    mixed[0].1 = "c";
    assert!(primitive_links(&mixed, &[]).is_empty());
}
