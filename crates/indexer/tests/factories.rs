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
