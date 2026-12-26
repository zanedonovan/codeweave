use cg_core::{Snapshot, Store};
use cg_indexer::index;
use std::{fs, path::Path};
use tempfile::tempdir;
fn put(d: &Path, p: &str, s: &str) {
    let p = d.join(p);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap()
}
fn links(s: &Snapshot, caller: &str) -> Vec<String> {
    let mut out = s
        .files
        .iter()
        .flat_map(|f| {
            f.edges
                .iter()
                .filter(|e| e.metadata["basis"] == "scoped-factory-result")
                .filter(|e| f.nodes.iter().any(|n| n.id == e.source && n.name == caller))
        })
        .map(|e| {
            s.files
                .iter()
                .flat_map(|f| &f.nodes)
                .find(|n| n.id == e.target)
                .unwrap()
                .qualified_name
                .clone()
        })
        .collect::<Vec<_>>();
    out.sort();
    out
}
#[test]
fn rust_associated_factory_scopes_preserve_self_and_local_trait_defaults() {
    let d = tempdir().unwrap();
    put(
        d.path(),
        "src/main.rs",
        r#"struct Foo { x:i32 }
struct Other { x:i32 }
impl Other { fn draw(&self) {} fn bar(&self) {} }
trait Drawable { fn draw(&self) {} }
impl Drawable for Foo {}
impl Foo {
 fn new() -> Self { Foo{x:0} }
 fn make(_v:i32) -> Foo { Foo{x:0} }
 fn bare() -> Option<Foo> {None}
 async fn waiting() -> Self {Foo{x:0}}
 fn foreign() -> another::Foo {unimplemented!()}
 fn bar(&self) {}
}
fn caller(){Foo::new().bar(); Foo::make(1).draw();}
mod child { fn nope(){Foo::new().bar();} }
fn invalid(){Foo::waiting().bar(); Foo::bare().bar(); Foo::foreign().bar(); Other::unknown().draw();}
"#,
    );
    let mut st = Store::memory().unwrap();
    index(&mut st, d.path(), "r", &Default::default()).unwrap();
    let s = st.snapshot("r").unwrap().unwrap();
    assert_eq!(links(&s, "caller"), vec!["Drawable::draw", "Foo::bar"]);
    assert!(links(&s, "invalid").is_empty());
    assert!(links(&s, "nope").is_empty());
}
#[test]
fn go_factory_uses_only_single_local_type_in_its_package_and_unique_promotion() {
    let d = tempdir().unwrap();
    let head = r#"package box
type Base struct{}
type Extra struct{}
type Foo struct{Base}
func New() *Foo{return &Foo{}}
func With(c int) (*Foo,error){return nil,nil}
func Alt() external.Foo {panic(1)}
func caller(){ New().Bar(); New().Draw(); With(1).Bar(); Alt().Bar() }
"#;
    put(d.path(), "main.go", head);
    put(
        d.path(),
        "methods.go",
        "package box\nfunc (*Foo) Bar() {}\nfunc (*Base) Draw() {}\nfunc (*Extra) Draw() {}",
    );
    put(
        d.path(),
        "foreign/m.go",
        "package box\ntype Foo struct{}\nfunc (*Foo) Bar() {}",
    );
    let mut st = Store::memory().unwrap();
    index(&mut st, d.path(), "g", &Default::default()).unwrap();
    assert_eq!(
        links(&st.snapshot("g").unwrap().unwrap(), "caller"),
        vec!["Base::Draw", "Foo::Bar"]
    );
    for (variant, want) in [
        (head.replace("struct{Base}", "struct{Base;Extra}"), 1),
        (
            format!("{head}\nfunc other(New func()*Foo){{New().Bar()}}"),
            0,
        ),
        (head.replace("struct{Base}", "struct{Base;Draw int}"), 1),
    ] {
        put(d.path(), "main.go", &variant);
        index(&mut st, d.path(), "g", &Default::default()).unwrap();
        assert_eq!(
            links(&st.snapshot("g").unwrap().unwrap(), "caller").len(),
            want
        )
    }
}

#[test]
fn go_literal_factory_is_not_a_global_method_name_fallback() {
    let d = tempdir().unwrap();
    let head = r#"package box
type Real struct{}
type Decoy struct{}
func(*Real) Serve() {}
func(*Decoy) Serve() {}
var (
 engine = func() *Real {return &Real{}}
)
func caller(){engine().Serve()}
"#;
    let mut st = Store::memory().unwrap();
    for (name, src, other, want) in [
        ("direct scoped provenance", head.into(), "", true),
        (
            "two names do not prove a direct typed literal",
            head.replace("engine = func()", "engine, unused = nil, func()"),
            "",
            false,
        ),
        (
            "mutable var overwritten in a different file",
            head.into(),
            "package box\nfunc reset(){engine = replacement}",
            false,
        ),
        (
            "address escapes",
            head.into(),
            "package box\nvar escaped = &engine",
            false,
        ),
        (
            "multiple declarations",
            head.into(),
            "package box\nvar engine = func()*Decoy{return nil}",
            false,
        ),
        (
            "shadow via receive",
            head.replace(
                "func caller(){engine().Serve()}",
                "func caller(){select{case engine:= <-ch:engine().Serve()}}",
            ),
            "",
            false,
        ),
        (
            "exported can be replaced externally",
            head.replace("engine", "Engine"),
            "",
            false,
        ),
        (
            "ambiguous result type",
            head.into(),
            "package box\ntype Real struct{}\n",
            false,
        ),
        (
            "non-concrete result",
            head.replace("func() *Real", "func() external.Real"),
            "",
            false,
        ),
        (
            "assignment list is still a write",
            head.into(),
            "package box\nfunc reset(){a,engine=b,replacement}",
            false,
        ),
        (
            "returned value cannot call a pointer-only method",
            head.replace(
                "func() *Real {return &Real{}}",
                "func() Real {return Real{}}",
            ),
            "",
            false,
        ),
        (
            "returned value can call a value method",
            head.replace(
                "func() *Real {return &Real{}}",
                "func() Real {return Real{}}",
            )
            .replace("func(*Real) Serve", "func(Real) Serve"),
            "",
            true,
        ),
        (
            "returned pointer can call a value method",
            head.replace("func(*Real) Serve", "func(Real) Serve"),
            "",
            true,
        ),
        (
            "extra argument at call site",
            head.replace("engine().Serve()", "engine(1).Serve()"),
            "",
            false,
        ),
        (
            "missing parameter on indirect factory",
            head.replace("func() *Real", "func(a int) *Real"),
            "",
            false,
        ),
        (
            "outer method requires an argument",
            head.replace("func(*Real) Serve()", "func(*Real) Serve(n int)"),
            "",
            false,
        ),
        (
            "outer method supplied extra argument",
            head.replace("engine().Serve()", "engine().Serve(1)"),
            "",
            false,
        ),
        (
            "go scope is directory plus package",
            head.into(),
            "package other\nfunc reset(){engine = replacement}",
            true,
        ),
    ] {
        put(d.path(), "caller.go", &src);
        put(
            d.path(),
            "other.go",
            if other.is_empty() {
                "package box"
            } else {
                other
            },
        );
        index(&mut st, d.path(), "g", &Default::default())
            .unwrap_or_else(|e| panic!("{name}: {e:#}"));
        let s = st.snapshot("g").unwrap().unwrap();
        assert_eq!(
            links(&s, "caller"),
            if want {
                vec!["Real::Serve".to_string()]
            } else {
                vec![]
            },
            "{name}"
        );
    }
}

#[test]
fn factory_heuristic_does_not_override_compiler_owned_method_file() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        enc: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let d = tempdir().unwrap();
    let p = d.path().join("repo");
    let defs = "package p\ntype Server struct{}\nfunc(*Server) Run(){}";
    put(
        &p,
        "main.go",
        "package p\nvar factory=func()*Server{return nil}\nfunc caller(){factory().Run()}",
    );
    put(&p, "server.go", defs);
    let scip = d.path().join("proof.scip");
    fs::write(
        &scip,
        Idx {
            docs: vec![Doc {
                path: "server.go".into(),
                text: defs.into(),
                enc: 1,
            }],
        }
        .encode_to_vec(),
    )
    .unwrap();
    let mut st = Store::memory().unwrap();
    index(&mut st, &p, "r", &Default::default()).unwrap();
    assert_eq!(
        links(&st.snapshot("r").unwrap().unwrap(), "caller"),
        ["Server::Run"]
    );
    index(
        &mut st,
        &p,
        "r",
        &cg_indexer::IndexOptions {
            scip: vec![scip],
            ..Default::default()
        },
    )
    .unwrap();
    assert!(links(&st.snapshot("r").unwrap().unwrap(), "caller").is_empty());
}

#[test]
fn go_addressable_fields_and_formals_observe_package_and_lexical_scope() {
    let d = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    let src="package p\ntype (\n A struct{}\n B struct{}\n Holder struct{ field *A }\n)\nfunc(*A) Set(s string){}\nfunc(B) Set(s string){}\nfunc(r *Holder) Use(s string){r.field.Set(s)}\nfunc Local(){v:=B{};v.Set(\"x\")}\nfunc Wrong(v A){v.Set(9)}\nfunc Shadow(v A){if true {v:=B{};v.Set(\"x\")}}\n";
    for (label, code, extra, want) in [
        ("start", src.into(), "package p", vec!["A::Set", "B::Set"]),
        (
            "retype",
            src.replace("field *A", "field B"),
            "package p",
            vec!["B::Set", "B::Set"],
        ),
        (
            "competing package type",
            src.into(),
            "package p\ntype (\n A struct{ n int }\n)\n",
            vec!["B::Set"],
        ),
        (
            "foreign package decoy",
            src.into(),
            "package other\ntype A struct{}\n",
            vec!["A::Set", "B::Set"],
        ),
        (
            "unknown default package name",
            src.replace("package p", "package p\nimport \"example.org/renamed\""),
            "package p",
            vec![],
        ),
        (
            "conditional",
            format!("//go:build custom\n\n{src}"),
            "package p",
            vec![],
        ),
        (
            "restored",
            src.into(),
            "package p",
            vec!["A::Set", "B::Set"],
        ),
    ] {
        put(d.path(), "defs.go", &code);
        put(d.path(), "other.go", extra);
        index(&mut store, d.path(), "r", &Default::default()).unwrap();
        let s = store.snapshot("r").unwrap().unwrap();
        let mut got = vec![];
        for f in &s.files {
            for e in &f.edges {
                if e.metadata["basis"] == "go-declared-receiver" {
                    let from = f.nodes.iter().find(|n| n.id == e.source).unwrap();
                    assert!(matches!(from.name.as_str(), "Use" | "Local"));
                    got.push(
                        f.nodes
                            .iter()
                            .find(|n| n.id == e.target)
                            .unwrap()
                            .qualified_name
                            .as_str(),
                    );
                }
            }
        }
        got.sort();
        assert_eq!(got, want, "{label}");
        let mut fresh = Store::memory().unwrap();
        index(&mut fresh, d.path(), "r", &Default::default()).unwrap();
        assert_eq!(
            s.files,
            fresh.snapshot("r").unwrap().unwrap().files,
            "{label}: warm/clean disagreement"
        );
    }
}
#[test]
fn go_named_factory_value_result_is_not_addressable() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    let s="package p\ntype Value struct{}\nfunc (*Value) Only(){}\nfunc New() Value{return Value{}}\nfunc caller(){New().Only()}\n";
    for (src, want) in [
        (s.to_owned(), false),
        (
            s.replace("New() Value{return Value{}", "New() *Value{return &Value{}"),
            true,
        ),
        (s.replace("(*Value)", "(Value)"), true),
    ] {
        put(d.path(), "p.go", &src);
        index(&mut st, d.path(), "r", &Default::default()).unwrap();
        assert_eq!(
            links(&st.snapshot("r").unwrap().unwrap(), "caller"),
            if want { vec!["Value::Only"] } else { vec![] }
        );
    }
}
#[test]
fn go_field_derivation_never_replaces_compiler_owned_source() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        enc: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let d = tempdir().unwrap();
    let p = d.path().join("repo");
    let src = "package p\ntype C struct{}\nfunc (C) F(){}\nfunc R(x C){x.F()}";
    put(&p, "main.go", src);
    let wanted = |s: Snapshot| {
        s.files
            .iter()
            .flat_map(|f| &f.edges)
            .any(|e| e.metadata["basis"] == "go-declared-receiver")
    };
    let mut store = Store::memory().unwrap();
    index(&mut store, &p, "r", &Default::default()).unwrap();
    assert!(wanted(store.snapshot("r").unwrap().unwrap()));
    let scip = d.path().join("test.scip");
    fs::write(
        &scip,
        Idx {
            docs: vec![Doc {
                path: "main.go".into(),
                text: src.into(),
                enc: 1,
            }],
        }
        .encode_to_vec(),
    )
    .unwrap();
    index(
        &mut store,
        &p,
        "r",
        &cg_indexer::IndexOptions {
            scip: vec![scip],
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!wanted(store.snapshot("r").unwrap().unwrap()));
}

#[test]
fn function_literal_with_changed_declaration_signature_does_not_keep_stale_members() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    let base="package app\ntype C struct{}\nfunc (*C) Ping(){}\nvar factory = func()*C{return &C{}}\nfunc caller(){factory().Ping()}\n";
    for (src, yes) in [
        (base.to_owned(), true),
        (
            base.replace("var factory =", "var factory func() *C ="),
            false,
        ),
        (
            base.replace("func()*C{return", "func(i int)*C{return"),
            false,
        ),
        (
            base.replace("func()*C{return &C{}}", "func()(*C,int){return &C{},0}"),
            false,
        ),
        (base.replace("Ping(){}", "Ping(rest ...int){}"), false),
        (base.replace("factory().Ping()", "factory().Ping(2)"), false),
        (base.replace("factory().Ping()", "factory(2).Ping()"), false),
        (base.into(), true),
    ] {
        put(d.path(), "app.go", &src);
        index(&mut st, d.path(), "r", &Default::default()).unwrap();
        let g = st.snapshot("r").unwrap().unwrap();
        let want = if yes {
            vec!["C::Ping".into()]
        } else {
            Vec::<String>::new()
        };
        assert_eq!(links(&g, "caller"), want, "{src}");
        let mut fresh = Store::memory().unwrap();
        index(&mut fresh, d.path(), "r", &Default::default()).unwrap();
        assert_eq!(
            links(&fresh.snapshot("r").unwrap().unwrap(), "caller"),
            want
        );
    }
}

#[test]
fn generic_factory_and_inherent_shadow_do_not_reuse_prior_concrete_result() {
    let root = tempdir().unwrap();
    let p = root.path();
    let mut db = Store::memory().unwrap();
    let plain="struct Item{v:i32}\nimpl Item { fn make()->Self{Item{v:1}} fn get(&self)->i32{self.v} }\nfn read()->i32{Item::make().get()}\n";
    for (src, want) in [
        (plain.into(), true),
        (plain.replace("fn make()", "fn make<T>()"), false),
        (
            plain.replace("->Self{Item{v:1}}", "->Option<Self>{Some(Item{v:1})}"),
            false,
        ),
        (
            plain.replace("fn read()->i32{", "fn read()->i32{ struct Item{}; "),
            false,
        ),
        (plain.into(), true),
    ] {
        put(p, "factory.rs", &src);
        index(&mut db, p, "r", &Default::default()).unwrap();
        let snap = db.snapshot("r").unwrap().unwrap();
        let endpoints = links(&snap, "read");
        assert_eq!(
            endpoints.iter().any(|e| e.ends_with("Item::get")),
            want,
            "{src} [{endpoints:?}]"
        );
        let mut fresh = Store::memory().unwrap();
        index(&mut fresh, p, "r", &Default::default()).unwrap();
        assert_eq!(
            endpoints,
            links(&fresh.snapshot("r").unwrap().unwrap(), "read")
        );
    }
}

#[test]
fn named_go_factory_tracks_pointer_on_actual_unique_promotion_route() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    let base="package p\ntype Base struct{}\nfunc (*Base) Work(){}\ntype W struct{ *Base }\nfunc New() W{return W{&Base{}}}\nfunc caller(){New().Work()}\n";
    for (label,src,wanted) in [
        ("direct pointer embedding",base.into(),Some("Base::Work")),
        ("nonaddressable value",base.replace("struct{ *Base }","struct{ Base }").replace("W{&Base{}}","W{Base{}}"),None),
        ("pointer result",base.replace("New() W{return W","New() *W{return &W"),Some("Base::Work")),
        ("nested value to pointer",base.replace("type W struct{ *Base }","type Mid struct{ *Base }\ntype W struct{ Mid }").replace("W{&Base{}}","W{Mid{&Base{}}}"),Some("Base::Work")),
        ("nested pointer to value",base.replace("type W struct{ *Base }","type Mid struct{ Base }\ntype W struct{ *Mid }").replace("W{&Base{}}","W{&Mid{Base{}}}"),Some("Base::Work")),
        ("equal-depth ambiguity",base.replace("type W struct{ *Base }","type Left struct{ *Base }\ntype Right struct{ *Base }\ntype W struct{ Left; Right }").replace("W{&Base{}}","W{Left{&Base{}},Right{&Base{}}}"),None),
        ("unknown competing embedding",base.replace("struct{ *Base }","struct{ *Base; Other.Unknown }").replace("W{&Base{}}","W{Base:&Base{}}"),None),
        ("embedded interface competing method",base.replace("type W struct{ *Base }","type Contract interface{ Work() }\ntype W struct{ Contract; *Base }").replace("W{&Base{}}","W{nil,&Base{}}"),None),
        ("nearer method shadows both embedded selectors",base.replace("type W struct{ *Base }","type Contract interface{ Work() }\ntype W struct{ Contract; *Base }").replace("W{&Base{}}","W{nil,&Base{}}").replace("func New()","func (W) Work(){}\nfunc New()"),Some("W::Work")),
        ("named pointer is not a legal embedding",base.replace("type W struct{ *Base }","type Contract *Base\ntype W struct{ Contract; *Base }").replace("W{&Base{}}","W{nil,&Base{}}"),None),
        ("nearer field blocker",base.replace("struct{ *Base }","struct{ *Base; Work int }").replace("W{&Base{}}","W{&Base{},0}"),None),
        ("nearer value method",base.replace("func New()","func (W) Work(){}\nfunc New()"),Some("W::Work")),
        ("nearer wrong arity not deeper method",base.replace("func New()","func (W) Work(n int){}\nfunc New()"),None),
        ("unsupported generic embed",base.replace("type Base struct{}","type Base[T any] struct{}").replace("*Base)","*Base[T])").replace("*Base }","*Base[int] }").replace("&Base{}","&Base[int]{}"),None),
        ("restored",base.into(),Some("Base::Work")),
    ] {
        put(p,"source.go",&src);index(&mut db,p,"r",&Default::default()).unwrap();let actual=links(&db.snapshot("r").unwrap().unwrap(),"caller");
        assert_eq!(actual,wanted.into_iter().map(str::to_owned).collect::<Vec<_>>(),"{label}: {src}");
        let mut fresh=Store::memory().unwrap();index(&mut fresh,p,"r",&Default::default()).unwrap();assert_eq!(actual,links(&fresh.snapshot("r").unwrap().unwrap(),"caller"));
    }
}

#[test]
fn named_factory_requires_both_observed_ordinary_argument_lists() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    let go="package p\ntype Config struct{}\ntype W struct{}\nfunc (*W) Work(c Config){}\nfunc New(c Config) *W{return &W{}}\nfunc caller(){New(Config{}).Work(Config{})}\n";
    for (label, s, want) in [
        ("ordinary", go.into(), true),
        (
            "factory missing",
            go.replace("caller(){New(Config{})", "caller(){New()"),
            false,
        ),
        (
            "member missing",
            go.replace(".Work(Config{})", ".Work()"),
            false,
        ),
        (
            "factory extra",
            go.replace("caller(){New(Config{})", "caller(){New(Config{},Config{})"),
            false,
        ),
        (
            "member extra",
            go.replace(".Work(Config{})", ".Work(Config{},Config{})"),
            false,
        ),
        (
            "grouped declaration counts every name",
            go.replace("Work(c Config)", "Work(a,b Config)")
                .replace("New(c Config)", "New(a,b Config)")
                .replace(
                    "caller(){New(Config{}).Work(Config{})",
                    "caller(){New(Config{},Config{}).Work(Config{},Config{})",
                ),
            true,
        ),
        (
            "grouped mismatch",
            go.replace("Work(c Config)", "Work(a,b Config)"),
            false,
        ),
        (
            "unnamed grouped parameters",
            go.replace("Work(c Config)", "Work(Config,Config)")
                .replace("New(c Config)", "New(Config,Config)")
                .replace(
                    "caller(){New(Config{}).Work(Config{})",
                    "caller(){New(Config{},Config{}).Work(Config{},Config{})",
                ),
            true,
        ),
        (
            "variadic factory",
            go.replace("New(c Config)", "New(c ...Config)"),
            true,
        ),
        (
            "variadic member",
            go.replace("Work(c Config)", "Work(c ...Config)"),
            true,
        ),
        (
            "tuple expansion",
            go.replace("New(c Config)", "New(a,b Config)")
                .replace(
                    "func caller()",
                    "func pair()(Config,Config){return Config{},Config{}}\nfunc caller()",
                )
                .replace("caller(){New(Config{})", "caller(){New(pair())"),
            false,
        ),
        (
            "spread",
            go.replace("New(c Config)", "New(c ...Config)")
                .replace("caller(){New(Config{})", "caller(){New([]Config{}...)"),
            false,
        ),
        (
            "conditional file",
            format!("//go:build custom\n\n{go}"),
            false,
        ),
        (
            "unknown default import",
            go.replace("package p\n", "package p\nimport \"example.com/opaque\"\n"),
            false,
        ),
        (
            "explicit alias is a known binding",
            go.replace("package p\n", "package p\nimport _ \"fmt\"\n"),
            true,
        ),
        ("restored", go.into(), true),
    ] {
        put(p, "source.go", &s);
        index(&mut db, p, "g", &Default::default()).unwrap();
        let actual = links(&db.snapshot("g").unwrap().unwrap(), "caller");
        assert_eq!(
            actual,
            if want { vec!["W::Work"] } else { vec![] },
            "{label}: {s}"
        );
    }
    fs::remove_file(p.join("source.go")).unwrap();
    let rs="struct C;\nstruct W{n:i32}\nimpl W {fn new(c:C)->Self { W{n:1} } fn work(&self,c:C){}}\nfn caller(){W::new(C).work(C);}\n";
    for (label, s, want) in [
        ("ordinary", rs.into(), true),
        (
            "factory missing",
            rs.replace("caller(){W::new(C)", "caller(){W::new()"),
            false,
        ),
        ("member missing", rs.replace(".work(C)", ".work()"), false),
        (
            "factory extra",
            rs.replace("caller(){W::new(C)", "caller(){W::new(C,C)"),
            false,
        ),
        ("member extra", rs.replace(".work(C)", ".work(C,C)"), false),
        (
            "two ordinary parameters",
            rs.replace("new(c:C)", "new(a:C,b:C)")
                .replace("work(&self,c:C)", "work(&self,a:C,b:C)")
                .replace(
                    "caller(){W::new(C).work(C)",
                    "caller(){W::new(C,C).work(C,C)",
                ),
            true,
        ),
        (
            "conditional parameter",
            rs.replace("new(c:C)", "new(#[cfg(any())] c:C)")
                .replace("caller(){W::new(C)", "caller(){W::new()"),
            false,
        ),
        (
            "conditional member",
            rs.replace("} fn work", "}\n#[cfg(any())]\nfn work"),
            false,
        ),
        (
            "unknown trait implementation",
            rs.replace("} fn work", "}}\nimpl Unknown for W{fn work"),
            false,
        ),
        (
            "generic member",
            rs.replace("fn work(&self", "fn work<T>(&self"),
            false,
        ),
        (
            "unsupported explicit self",
            rs.replace("fn work(&self", "fn work(self: &Self"),
            false,
        ),
        ("restored", rs.into(), true),
    ] {
        put(p, "source.rs", &s);
        index(&mut db, p, "rs", &Default::default()).unwrap();
        let actual = links(&db.snapshot("rs").unwrap().unwrap(), "caller");
        assert_eq!(
            actual,
            if want { vec!["W::work"] } else { vec![] },
            "{label}: {s}"
        );
        let mut fresh = Store::memory().unwrap();
        index(&mut fresh, p, "rs", &Default::default()).unwrap();
        assert_eq!(
            actual,
            links(&fresh.snapshot("rs").unwrap().unwrap(), "caller")
        );
    }
}

#[test]
fn named_go_pointer_route_uses_same_package_unique_declarations_and_compiler_authority() {
    let d = tempdir().unwrap();
    let p = d.path().join("project");
    let head="package p\ntype Base struct{}\nfunc (*Base) Work(){}\ntype W struct{ *Base }\nfunc New() W{return W{&Base{}}}\n";
    let caller = "package p\nfunc caller(){New().Work()}\n";
    let types = "package p\ntype Base struct{}\nfunc (*Base) Work(){}\n";
    let embedding = "package p\ntype W struct{ *Base }\n";
    let factory = "package p\nfunc New() W{return W{&Base{}}}\n";
    put(&p, "provider.go", types);
    put(&p, "embedding.go", embedding);
    put(&p, "factory.go", factory);
    put(&p, "consumer.go", caller);
    put(&p, "other/provider.go", head);
    let mut db = Store::memory().unwrap();
    let hit = |s: &Store| links(&s.snapshot("r").unwrap().unwrap(), "caller");
    index(&mut db, &p, "r", &Default::default()).unwrap();
    assert_eq!(hit(&db), vec!["Base::Work"]);
    // A package declaration of the apparent builtin can turn a named
    // embedding into an interface. Full census is required across files.
    put(
        &p,
        "embedding.go",
        "package p\ntype Contract string\ntype W struct{ Contract; *Base }\n",
    );
    put(
        &p,
        "factory.go",
        "package p\nfunc New() W{return W{Contract(\"x\"),&Base{}}}\n",
    );
    index(&mut db, &p, "r", &Default::default()).unwrap();
    assert_eq!(hit(&db), vec!["Base::Work"]);
    put(
        &p,
        "builtin.go",
        "package p\ntype string interface{ Work() }\n",
    );
    put(
        &p,
        "factory.go",
        "package p\nfunc New() W{return W{nil,&Base{}}}\n",
    );
    index(&mut db, &p, "r", &Default::default()).unwrap();
    assert!(hit(&db).is_empty());
    fs::remove_file(p.join("builtin.go")).unwrap();
    put(&p, "embedding.go", embedding);
    put(&p, "factory.go", factory);
    for (path, src) in [
        ("competing.go", "package p\nconst New=1\n"),
        ("competing.go", "package p\ntype Base struct{}\n"),
        ("competing.go", "package p\nfunc (Base) Work(){}\n"),
    ] {
        put(&p, path, src);
        index(&mut db, &p, "r", &Default::default()).unwrap();
        assert!(hit(&db).is_empty(), "{src}");
        fs::remove_file(p.join(path)).unwrap();
    }
    index(&mut db, &p, "r", &Default::default()).unwrap();
    assert_eq!(hit(&db), vec!["Base::Work"]);
    for file in ["provider.go", "embedding.go", "factory.go", "consumer.go"] {
        let proof = d.path().join(format!("{file}.scip"));
        let mut bytes = vec![0x12, 2 + file.len() as u8, 0x0a, file.len() as u8];
        bytes.extend(file.as_bytes());
        fs::write(&proof, bytes).unwrap();
        let mut authority = Store::memory().unwrap();
        index(&mut authority, &p, "r", &Default::default()).unwrap();
        index(
            &mut authority,
            &p,
            "r",
            &cg_indexer::IndexOptions {
                scip: vec![proof],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(hit(&authority).is_empty(), "{file}");
    }
    fs::remove_file(p.join("provider.go")).unwrap();
    index(&mut db, &p, "r", &Default::default()).unwrap();
    assert!(hit(&db).is_empty());
    put(&p, "provider.go", types);
    index(&mut db, &p, "r", &Default::default()).unwrap();
    assert_eq!(hit(&db), vec!["Base::Work"]);
}


// The first nine sources below reproduce the exact authored compiler/type
// controls for fixed-prefix direct tails; no runtime/type-equivalence claim.
#[test]
fn named_go_variadic_direct_tails_observe_minima_and_exact_sites() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut warm = Store::memory().unwrap();
    let base = "package p\ntype Config struct{}\ntype W struct{}\nfunc (*W) Work(c Config){}\nfunc New(c Config) *W{return &W{}}\nfunc caller(){New(Config{}).Work(Config{})}\n";
    let factory = base.replace("New(c Config)", "New(first, second Config, rest ...Config)");
    let member = base.replace("Work(c Config)", "Work(first Config, rest ...Config)");
    let args = |n: usize| vec!["Config{}"; n].join(",");
    let mut cases = Vec::new();
    for (n, want) in [(2, true), (3, true), (5, true), (1, false)] {
        cases.push((
            factory.replace(
                "New(Config{}).Work(Config{})",
                &format!("New({}).Work(Config{{}})", args(n)),
            ),
            want,
        ));
    }
    for (n, want) in [(1, true), (2, true), (4, true), (0, false)] {
        cases.push((
            member.replace(
                "New(Config{}).Work(Config{})",
                &format!("New(Config{{}}).Work({})", args(n)),
            ),
            want,
        ));
    }
    cases.push((
        base.replace("New(c Config)", "New(c ...Config)").replace(
            "func caller(){New(Config{}).Work(Config{})}",
            "func caller(){items:=[]Config{{}};New(items...).Work(Config{})}",
        ),
        false,
    ));
    // Extra native-only control with an astral scalar before the raw call.
    let astral = factory.replace(
        "func caller(){New(Config{})",
        "func caller(){/* 🧪 */New(Config{},Config{})",
    );
    cases.push((astral, true));
    for (src, want) in cases {
        put(p, "source.go", &src);
        let report = index(&mut warm, p, "r", &Default::default()).unwrap();
        assert!(report.published, "{src}");
        let snap = warm.snapshot("r").unwrap().unwrap();
        let expected = if want {
            vec!["W::Work".to_owned()]
        } else {
            vec![]
        };
        assert_eq!(links(&snap, "caller"), expected, "{src}");
        if want {
            let (line, call) = src
                .lines()
                .enumerate()
                .find(|(_, l)| l.starts_with("func caller()"))
                .unwrap();
            let col = call[..call.find("New(").unwrap()].encode_utf16().count() as u32;
            let line = line as u32 + 1;
            let raws = warm.raw_cache("r").unwrap();
            let [(_, raw)] = raws.as_slice() else {
                panic!("expected one raw file: {src}")
            };
            let caller = raw.nodes.iter().find(|n| n.name == "caller").unwrap();
            let sites = raw
                .references
                .iter()
                .filter(|r| {
                    r.from_node_id == caller.id
                        && r.reference_kind == "calls"
                        && r.reference_name == "New().Work"
                })
                .map(|r| (r.line, r.column))
                .collect::<Vec<_>>();
            assert_eq!(sites, vec![(line, col)], "raw call: {src}");
            let edge = snap.files[0]
                .edges
                .iter()
                .filter(|e| e.metadata["basis"] == "scoped-factory-result" && e.source == caller.id)
                .map(|e| (e.line, e.column))
                .collect::<Vec<_>>();
            assert_eq!(
                edge,
                vec![(Some(line), Some(col))],
                "exact edge site: {src}"
            );
        }
        let mut fresh = Store::memory().unwrap();
        index(&mut fresh, p, "r", &Default::default()).unwrap();
        let fresh = fresh.snapshot("r").unwrap().unwrap();
        assert_eq!(snap.revision, fresh.revision);
        assert_eq!(snap.files, fresh.files, "warm/fresh: {src}");
    }
    // The final positive input remains exact and is an actual no-op.
    let before = warm.snapshot("r").unwrap().unwrap();
    let again = index(&mut warm, p, "r", &Default::default()).unwrap();
    assert!(!again.published);
    assert_eq!((again.extracted, again.reused), (0, 1));
    let after = warm.snapshot("r").unwrap().unwrap();
    assert_eq!(before.revision, after.revision);
    assert_eq!(before.files, after.files);
}

#[test]
fn named_go_variadic_declaration_shape_and_argument_bounds() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    let header = "package p\ntype Config struct{}\ntype W struct{}\nfunc (*W) Work(c Config){}\n";
    let make = |params: &str, call: &str| {
        format!("{header}func New({params}) *W{{return &W{{}}}}\nfunc caller(){{{call}.Work(Config{{}})}}\n")
    };
    let positive = make("c ...Config", "New(Config{})");
    let entries = [
        ("ordinary named tail", positive.clone(), true),
        (
            "blank names repeat legally",
            make("_, _ Config, _ ...Config", "New(Config{},Config{})"),
            true,
        ),
        ("unnamed tail", make("...Config", "New(Config{})"), false),
        (
            "unnamed member tail",
            positive.replace("Work(c Config)", "Work(...Config)"),
            false,
        ),
        (
            "pointer tail element",
            make("c ...*Config", "New(&Config{})"),
            false,
        ),
        (
            "slice tail element",
            make("c ...[]Config", "New([]Config{})"),
            false,
        ),
        (
            "unnamed prefix",
            make("Config, c ...Config", "New(Config{})"),
            false,
        ),
        (
            "duplicate named prefix and tail",
            make("c Config, c ...Config", "New(Config{})"),
            false,
        ),
        (
            "duplicate grouped prefix",
            make("a,a Config, tail ...Config", "New(Config{},Config{})"),
            false,
        ),
        (
            "nonfinal tail",
            make("rest ...Config, head Config", "New(Config{})"),
            false,
        ),
        (
            "multiple tails",
            make("a ...Config, b ...Config", "New(Config{})"),
            false,
        ),
        (
            "multiple-name tail",
            make("a,b ...Config", "New(Config{})"),
            false,
        ),
        (
            "generic factory",
            positive
                .replace("func New(", "func New[T any](")
                .replace("New(Config{}).Work", "New[Config](Config{}).Work"),
            false,
        ),
        (
            "tuple expansion",
            make("a,b Config, rest ...Config", "New(pair())").replace(
                "func caller()",
                "func pair()(Config,Config){return Config{},Config{}}\nfunc caller()",
            ),
            false,
        ),
        (
            "member explicit spread",
            positive
                .replace("Work(c Config)", "Work(rest ...Config)")
                .replace(".Work(Config{})", ".Work([]Config{}...)"),
            false,
        ),
    ];
    for (label, src, want) in entries {
        put(p, "source.go", &src);
        let old = db.snapshot("r").unwrap();
        match index(&mut db, p, "r", &Default::default()) {
            Ok(_) => assert_eq!(
                links(&db.snapshot("r").unwrap().unwrap(), "caller"),
                if want {
                    vec!["W::Work".to_owned()]
                } else {
                    vec![]
                },
                "{label}: {src}"
            ),
            Err(err) => {
                assert!(
                    matches!(
                        label,
                        "unnamed prefix"
                            | "duplicate named prefix and tail"
                            | "duplicate grouped prefix"
                            | "nonfinal tail"
                            | "multiple tails"
                            | "multiple-name tail"
                    ),
                    "unexpected refusal for {label}: {err}"
                );
                // A malformed declaration can be refused, but valid unsupported
                // declarations and argument syntax must still index.
                let before = old.unwrap();
                let after = db.snapshot("r").unwrap().unwrap();
                assert_eq!(before.revision, after.revision);
                assert_eq!(before.files, after.files);
            }
        }
    }
    let args = |n: usize| vec!["Config{}"; n].join(",");
    let assert_raw_site = |db: &Store, label: &str| {
        let raws = db.raw_cache("r").unwrap();
        let [(_, raw)] = raws.as_slice() else {
            panic!("expected one raw file: {label}");
        };
        let caller = raw.nodes.iter().find(|n| n.name == "caller").unwrap();
        let sites = raw
            .references
            .iter()
            .filter(|r| {
                r.from_node_id == caller.id
                    && r.reference_kind == "calls"
                    && r.reference_name == "New().Work"
            })
            .map(|r| (r.line, r.column))
            .collect::<Vec<_>>();
        assert_eq!(sites, vec![(6, 14)], "{label}");
    };
    // The pinned Go grammar can parse a long grouped prefix as unnamed
    // parameters even without an error node. Preserve the exact old grouped
    // fixture: a valid Go spelling is not proof of the missing named fields.
    let grouped = (0..31)
        .map(|i| format!("p{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let declaration = format!("{grouped} Config, rest ...Config");
    let src = make(&declaration, &format!("New({})", args(31)));
    put(p, "source.go", &src);
    index(&mut db, p, "r", &Default::default()).unwrap();
    assert!(links(&db.snapshot("r").unwrap().unwrap(), "caller").is_empty());
    assert_raw_site(&db, "parser-opaque grouped 31/31");

    // Individually typed names isolate the declaration/observed count bounds
    // from that parser ambiguity; small grouped-name positives remain above.
    let named_prefix = |n: usize| {
        (0..n)
            .map(|i| format!("p{i} Config"))
            .collect::<Vec<_>>()
            .join(",")
    };
    for (prefix, observed, want) in [
        (31, 30, false),
        (31, 31, true),
        (31, 32, true),
        (31, 33, false),
        (32, 32, false),
    ] {
        let declaration = format!("{}, rest ...Config", named_prefix(prefix));
        let call = format!("New({})", args(observed));
        let src = make(&declaration, &call);
        put(p, "source.go", &src);
        index(&mut db, p, "r", &Default::default()).unwrap();
        assert_eq!(
            links(&db.snapshot("r").unwrap().unwrap(), "caller"),
            if want {
                vec!["W::Work".to_owned()]
            } else {
                vec![]
            },
            "factory {prefix}/{observed}"
        );
        assert_raw_site(&db, &format!("factory {prefix}/{observed}"));
        let src=format!("package p\ntype Config struct{{}}\ntype W struct{{}}\nfunc (*W) Work({declaration}){{}}\nfunc New() *W{{return &W{{}}}}\nfunc caller(){{New().Work({})}}\n",args(observed));
        put(p, "source.go", &src);
        index(&mut db, p, "r", &Default::default()).unwrap();
        assert_eq!(
            links(&db.snapshot("r").unwrap().unwrap(), "caller"),
            if want {
                vec!["W::Work".to_owned()]
            } else {
                vec![]
            },
            "member {prefix}/{observed}"
        );
        assert_raw_site(&db, &format!("member {prefix}/{observed}"));
    }
    put(p, "source.go", &positive);
    index(&mut db, p, "r", &Default::default()).unwrap();
    assert_eq!(
        links(&db.snapshot("r").unwrap().unwrap(), "caller"),
        vec!["W::Work"]
    );
}

#[test]
fn named_go_variadic_nearest_and_compiler_authority_retract_in_pinned_view() {
    use cg_core::{CatalogEdgeScope, LocalIndexRequest};
    let d = tempdir().unwrap();
    let p = d.path().join("project");
    let provider="package p\ntype Config struct{}\ntype Base struct{}\nfunc (*Base) Work(rest ...Config){}\n";
    let embedding = "package p\ntype W struct{ *Base }\n";
    let factory = "package p\nfunc New(rest ...Config) W{return W{&Base{}}}\n";
    let caller = "package p\nfunc caller(){New().Work()}\n";
    for (file, src) in [
        ("provider.go", provider),
        ("embedding.go", embedding),
        ("factory.go", factory),
        ("consumer.go", caller),
    ] {
        put(&p, file, src);
    }
    let path = d.path().join("graph.sqlite");
    let mut w = Store::open(&path).unwrap();
    index(&mut w, &p, "r", &Default::default()).unwrap();
    let old = w.snapshot("r").unwrap().unwrap();
    assert_eq!(links(&old, "caller"), vec!["Base::Work"]);
    let caller_id = old
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .find(|n| n.name == "caller")
        .unwrap()
        .id
        .clone();
    let target_id = old
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .find(|n| n.qualified_name == "Base::Work")
        .unwrap()
        .id
        .clone();
    let query = LocalIndexRequest::Edges {
        ids: vec![caller_id],
        scope: CatalogEdgeScope::Outgoing,
        kinds: vec!["calls".into()],
    };
    let reader = Store::open_read_only(&path).unwrap();
    let pinned = reader.read_view().unwrap();
    let prior = serde_json::to_value(pinned.inspect_index("r", &query).unwrap()).unwrap();
    assert!(prior["edges"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["target"] == target_id));
    // The closer declaration still competes even when its minimum is unmet
    // or its variadic element is outside the supported declaration profile.
    for nearer in [
        "func (W) Work(head Config, rest ...Config){}",
        "func (W) Work(rest ...*Config){}",
    ] {
        put(&p, "embedding.go", &format!("{embedding}{nearer}\n"));
        index(&mut w, &p, "r", &Default::default()).unwrap();
        assert!(
            links(&w.snapshot("r").unwrap().unwrap(), "caller").is_empty(),
            "{nearer}"
        );
        assert_eq!(
            serde_json::to_value(pinned.inspect_index("r", &query).unwrap()).unwrap(),
            prior
        );
        let current =
            serde_json::to_value(w.read_view().unwrap().inspect_index("r", &query).unwrap())
                .unwrap();
        assert_ne!(current["revision"], prior["revision"]);
        assert!(current["edges"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["target"] != target_id));
        let mut fresh = Store::memory().unwrap();
        index(&mut fresh, &p, "r", &Default::default()).unwrap();
        assert_eq!(
            w.snapshot("r").unwrap().unwrap().files,
            fresh.snapshot("r").unwrap().unwrap().files
        );
    }
    drop(pinned);
    put(&p, "embedding.go", embedding);
    index(&mut w, &p, "r", &Default::default()).unwrap();
    assert_eq!(
        links(&w.snapshot("r").unwrap().unwrap(), "caller"),
        vec!["Base::Work"]
    );
    for file in ["provider.go", "embedding.go", "factory.go", "consumer.go"] {
        let proof = d.path().join(format!("{file}.scip"));
        let mut bytes = vec![0x12, 2 + file.len() as u8, 0x0a, file.len() as u8];
        bytes.extend(file.as_bytes());
        fs::write(&proof, bytes).unwrap();
        let mut authority = Store::memory().unwrap();
        index(&mut authority, &p, "r", &Default::default()).unwrap();
        assert_eq!(
            links(&authority.snapshot("r").unwrap().unwrap(), "caller"),
            vec!["Base::Work"]
        );
        index(
            &mut authority,
            &p,
            "r",
            &cg_indexer::IndexOptions {
                scip: vec![proof],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            links(&authority.snapshot("r").unwrap().unwrap(), "caller").is_empty(),
            "{file}"
        );
    }
    fs::remove_file(p.join("provider.go")).unwrap();
    index(&mut w, &p, "r", &Default::default()).unwrap();
    assert!(links(&w.snapshot("r").unwrap().unwrap(), "caller").is_empty());
    put(&p, "provider.go", provider);
    index(&mut w, &p, "r", &Default::default()).unwrap();
    assert_eq!(
        links(&w.snapshot("r").unwrap().unwrap(), "caller"),
        vec!["Base::Work"]
    );
    let mut fresh = Store::memory().unwrap();
    index(&mut fresh, &p, "r", &Default::default()).unwrap();
    assert_eq!(
        w.snapshot("r").unwrap().unwrap().files,
        fresh.snapshot("r").unwrap().unwrap().files
    );
}

#[cfg(target_os = "linux")]
const GO_CROSS_CALLER: &str = "package fixture\nfunc (r *Repo) Save(k string) { r.db.Put(k); r.db.Flush() }\nfunc Direct(d *DB) { d.Put(\"k\"); d.Flush() }\n";
#[cfg(target_os = "linux")]
const GO_CROSS_TYPES: &str =
    "package fixture\ntype DB struct{}\ntype Repo struct { db *DB }\ntype Decoy struct{}\n";
#[cfg(target_os = "linux")]
const GO_CROSS_METHODS: &str = "package fixture\nfunc (d *DB) Put(k string) {}\nfunc (d *DB) Flush() {}\nfunc (d *Decoy) Put(k string) {}\nfunc (d *Decoy) Flush() {}\n";
#[cfg(target_os = "linux")]
fn go_cross_fixture(root: &Path) {
    put(root, "repo.go", GO_CROSS_CALLER);
    put(root, "types.go", GO_CROSS_TYPES);
    put(root, "store.go", GO_CROSS_METHODS);
    put(root,"local.go","package fixture\ntype Local struct{}\nfunc (l *Local) Put(k string) {}\nfunc LocalCall(l *Local) { l.Put(\"k\") }\n");
    put(
        root,
        "other/store.go",
        "package other\ntype DB struct{}\nfunc (d *DB) Put(k string) {}\nfunc (d *DB) Flush() {}\n",
    );
    put(root, "go.mod", "module example.org/fixture\ngo 1.23\n");
    put(root, "spannercg.json", "{\"exclude\":[\"omitted.go\"]}");
}
#[cfg(target_os = "linux")]
fn cross_go_edges(s: &Snapshot) -> std::collections::BTreeSet<(String, String, u32, u32)> {
    let nodes: std::collections::BTreeMap<_, _> = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect();
    let mut cross = std::collections::BTreeSet::new();
    let mut local = 0;
    for e in s
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.kind == "calls")
    {
        let from = nodes[&e.source];
        let to = nodes[&e.target];
        if from.file_path == "repo.go"
            && matches!(from.qualified_name.as_str(), "Repo::Save" | "Direct")
        {
            assert_eq!(to.file_path, "store.go");
            assert_eq!(to.kind, "method");
            assert_eq!(e.metadata["basis"], "go-declared-receiver-cross-file");
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert_eq!(e.provenance, "heuristic");
            assert!(cross.insert((
                from.qualified_name.clone(),
                to.qualified_name.clone(),
                e.line.unwrap(),
                e.column.unwrap()
            )));
        }
        if from.file_path == "local.go" && from.qualified_name == "LocalCall" {
            assert_eq!(to.file_path, "local.go");
            assert_eq!(to.qualified_name, "Local::Put");
            assert_eq!(e.metadata["basis"], "go-declared-receiver");
            local += 1;
        }
    }
    assert_eq!(local, 1);
    cross
}
#[cfg(target_os = "linux")]
fn expected_go_cross(field_ty: &str) -> std::collections::BTreeSet<(String, String, u32, u32)> {
    std::collections::BTreeSet::from([
        ("Repo::Save".into(), format!("{field_ty}::Put"), 2, 32),
        ("Repo::Save".into(), format!("{field_ty}::Flush"), 2, 45),
        ("Direct".into(), "DB::Put".into(), 3, 21),
        ("Direct".into(), "DB::Flush".into(), 3, 33),
    ])
}
#[cfg(target_os = "linux")]
fn cross_go_raw(store: &Store) -> Vec<cg_core::Reference> {
    store
        .raw_cache("r")
        .unwrap()
        .into_iter()
        .find(|(_, f)| f.path == "repo.go")
        .unwrap()
        .1
        .references
        .into_iter()
        .filter(|r| r.reference_kind == "calls")
        .collect()
}
#[cfg(target_os = "linux")]
#[test]
fn go_cross_file_formal_and_field_receivers_have_exact_held_package_authority() {
    let d = tempdir().unwrap();
    let root = d.path();
    go_cross_fixture(root);
    let mut store = Store::memory().unwrap();
    index(&mut store, root, "r", &Default::default()).unwrap();
    let first = store.snapshot("r").unwrap().unwrap();
    assert_eq!(cross_go_edges(&first), expected_go_cross("DB"));
    let raw = cross_go_raw(&store);
    assert_eq!(
        raw.iter()
            .map(|r| (r.reference_name.as_str(), r.line, r.column))
            .collect::<Vec<_>>(),
        vec![
            ("r.db.Put", 2, 32),
            ("r.db.Flush", 2, 45),
            ("d.Put", 3, 21),
            ("d.Flush", 3, 33)
        ]
    );
    assert!(
        !index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );
    put(
        root,
        "types.go",
        &GO_CROSS_TYPES.replace("db *DB", "db *Decoy"),
    );
    assert!(
        index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );
    let retyped = store.snapshot("r").unwrap().unwrap();
    assert_eq!(cross_go_edges(&retyped), expected_go_cross("Decoy"));
    assert_eq!(cross_go_raw(&store), raw);
    let mut fresh = Store::memory().unwrap();
    index(&mut fresh, root, "r", &Default::default()).unwrap();
    assert_eq!(fresh.snapshot("r").unwrap().unwrap(), retyped);
    put(root, "types.go", GO_CROSS_TYPES);
    index(&mut store, root, "r", &Default::default()).unwrap();
    assert_eq!(store.snapshot("r").unwrap().unwrap(), first);
    assert_eq!(cross_go_raw(&store), raw);
    // The omitted file never enters raw extraction, but its directory entry
    // retracts the package certificate. Existing same-file evidence is unchanged.
    put(root, "omitted.go", "package fixture\ntype DB struct{}\n");
    assert!(
        index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );
    let withheld = store.snapshot("r").unwrap().unwrap();
    assert!(cross_go_edges(&withheld).is_empty());
    assert!(withheld.files.iter().all(|f| f.path != "omitted.go"));
    assert_eq!(cross_go_raw(&store), raw);
    let mut fresh = Store::memory().unwrap();
    index(&mut fresh, root, "r", &Default::default()).unwrap();
    assert_eq!(fresh.snapshot("r").unwrap().unwrap(), withheld);
    assert!(
        !index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );
    fs::remove_file(root.join("omitted.go")).unwrap();
    index(&mut store, root, "r", &Default::default()).unwrap();
    assert_eq!(store.snapshot("r").unwrap().unwrap(), first);
}
#[cfg(target_os = "linux")]
#[test]
fn go_cross_file_undetermined_siblings_and_compiler_authority_withhold_only_new_profile() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        enc: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let d = tempdir().unwrap();
    let root = d.path().join("repo");
    fs::create_dir(&root).unwrap();
    go_cross_fixture(&root);
    let mut store = Store::memory().unwrap();
    index(&mut store, &root, "r", &Default::default()).unwrap();
    let first = store.snapshot("r").unwrap().unwrap();
    assert_eq!(cross_go_edges(&first), expected_go_cross("DB"));
    for (name, body) in [
        ("variant_linux.go", "package fixture\n"),
        ("conditional.go", "//go:build custom\n\npackage fixture\n"),
        ("bom.go", "\u{feff}//go:build custom\n\npackage fixture\n"),
        ("legacy.go", "//+build custom\n\npackage fixture\n"),
        ("variant_test.go", "package fixture\n"),
        ("foreign.go", "package other\n"),
        ("Types.go", "package fixture\nfunc Extra() {}\n"),
        ("unknown.go", "package fixture\nvar localVariable int\n"),
    ] {
        put(&root, name, body);
        index(&mut store, &root, "r", &Default::default()).unwrap();
        assert!(
            cross_go_edges(&store.snapshot("r").unwrap().unwrap()).is_empty(),
            "{name}"
        );
        fs::remove_file(root.join(name)).unwrap();
    }
    put(
        &root,
        "repo.go",
        &GO_CROSS_CALLER.replace("package fixture", "package fixture\nimport _ \"unsafe\""),
    );
    index(&mut store, &root, "r", &Default::default()).unwrap();
    assert!(cross_go_edges(&store.snapshot("r").unwrap().unwrap()).is_empty());
    put(&root, "repo.go", GO_CROSS_CALLER);
    let scip = d.path().join("proof.scip");
    for (path, text) in [
        ("repo.go", GO_CROSS_CALLER),
        ("types.go", GO_CROSS_TYPES),
        ("store.go", GO_CROSS_METHODS),
    ] {
        fs::write(
            &scip,
            Idx {
                docs: vec![Doc {
                    path: path.into(),
                    text: text.into(),
                    enc: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        // Each separate compiler-owned endpoint is an independent scope.
        // Do not disable the existing completeness guard when switching inputs.
        let mut covered_store = Store::memory().unwrap();
        index(
            &mut covered_store,
            &root,
            "r",
            &cg_indexer::IndexOptions {
                scip: vec![scip.clone()],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            cross_go_edges(&covered_store.snapshot("r").unwrap().unwrap()).is_empty(),
            "{path}"
        );
    }
    index(&mut store, &root, "r", &Default::default()).unwrap();
    assert_eq!(store.snapshot("r").unwrap().unwrap(), first);
}
