use cg_core::{Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use std::fs;
use tempfile::tempdir;
fn calls(s: &Snapshot, basis: &str) -> Vec<(String, String)> {
    let nodes = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (n.id.as_str(), n.qualified_name.as_str()))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut out = s
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.kind == "calls" && e.metadata["basis"] == basis)
        .map(|e| (nodes[&*e.source].into(), nodes[&*e.target].into()))
        .collect::<Vec<_>>();
    out.sort();
    out
}
const GO:&str="package main\ntype Config struct{}\ntype Foo struct{}\ntype Decoy struct{}\nfunc With(c Config) (*Foo, error) { return &Foo{}, nil }\nfunc (f *Foo) Build() {}\nfunc (d *Decoy) Build() {}\n";
#[test]
fn go_result_slot_scopes_arity_shadows_and_warm_retraction() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    let caller = "f, err := With(Config{}); if err == nil { f.Build() }";
    for(label,src,ok)in [
 ("checked",format!("{GO}func caller(){{{caller}}}"),true),
 ("old literal",format!("{GO}func caller(){{With(Config{{}}).Build()}}"),false),
 ("wrong slot",format!("{GO}func caller(){{x, f := With(Config{{}}); _ = x; f.Build()}}"),false),
 ("wrong type",format!("{GO}func caller(){{{}}}",caller.replace("Config{}","Decoy{}")),false),
 ("shadowed binding",format!("{GO}func caller(){{f,err:=With(Config{{}}); if err==nil{{f:= &Decoy{{}}; f.Build()}}}}"),false),
 ("pre-bound",format!("{GO}func caller(f interface{{}}){{{caller}}}"),false),
 ("factory shadow",format!("{GO}func caller(With func(Config)(*Decoy,error)){{{caller}}}"),false),
 ("point not dominated",format!("{GO}func caller(){{{{f,_:=With(Config{{}});_ = f}}; f.Build()}}"),false),
 ("bad result",format!("{}func caller(){{{caller}}}",GO.replace("(*Foo, error)","(interface{}, error)")),false),
 ("unverified call arity",format!("{GO}func caller(){{{}}}",caller.replace("f.Build()","f.Build(1)")),false),
 ("no invocation",format!("{GO}func caller(){{{}}}",caller.replace("f.Build()","_ = f")),false),
 ("niladic factory",format!("{}func caller(){{{}}}",GO.replace("(c Config)","()"),caller.replace("Config{}","")),true),
 ("receiver writes",format!("{GO}func caller(){{{}}}",caller.replace("f.Build()","f = nil; f.Build()")),false),
 ("overwritten method declaration",format!("{GO}func (*Foo) Build(){{}}\nfunc caller(){{{caller}}}"),false),
 ("built-in error shadow",format!("{GO}type error struct{{}}\nfunc caller(){{{caller}}}"),false),
 ]{fs::write(d.path().join("main.go"),src).unwrap();index(&mut st,d.path(),"g",&Default::default()).unwrap_or_else(|e|panic!("{label}: {e:#}"));
 assert_eq!(calls(&st.snapshot("g").unwrap().unwrap(),"go-unpacked-declared-result"),if ok{vec![("caller".into(),"Foo::Build".into())]}else{vec![]},"{label}");}
    fs::write(
        d.path().join("main.go"),
        format!("{GO}func caller(){{{caller}}}"),
    )
    .unwrap();
    fs::write(d.path().join("z.go"), "package main\ntype Foo struct{}\n").unwrap();
    index(&mut st, d.path(), "g", &Default::default()).unwrap();
    assert!(calls(
        &st.snapshot("g").unwrap().unwrap(),
        "go-unpacked-declared-result"
    )
    .is_empty());
    fs::write(d.path().join("z.go"), "package other\ntype Foo struct{}\n").unwrap();
    let rep = index(&mut st, d.path(), "g", &Default::default()).unwrap();
    assert!(rep.reused > 0);
    assert_eq!(
        calls(
            &st.snapshot("g").unwrap().unwrap(),
            "go-unpacked-declared-result"
        )
        .len(),
        1
    );
}
const PAS: &str = r#"unit Main;
interface
type
 TBar = class procedure Ping; end;
 TDecoy = class procedure Ping; end;
 TBox = class class function Make: TBar; constructor Create; procedure Own; end;
implementation
procedure TBar.Ping; begin end;
procedure TDecoy.Ping; begin end;
class function TBox.Make: TBar; begin Result := nil; end;
constructor TBox.Create; begin end;
procedure TBox.Own; begin end;
"#;
#[test]
fn pascal_owned_niladic_declarations_and_property_control() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    let run = "procedure Run(obj: TObject; b: TBar); var t: TBox; begin\n";
    for (label, src, want) in [
        (
            "public declaration",
            format!(
                "{}{run} b.Ping; end;\nend.",
                PAS.replacen("procedure Ping;", "public procedure Ping;", 1)
            ),
            vec!["TBar::Ping"],
        ),
        (
            "strict private member",
            format!(
                "{}{run} b.Ping; end;\nend.",
                PAS.replacen("procedure Ping;", "strict private procedure Ping;", 1)
            ),
            vec![],
        ),
        (
            "strict protected factory",
            format!(
                "{}{run} TBox.Make.Ping; end;\nend.",
                PAS.replacen(
                    "class function Make: TBar;",
                    "strict protected class function Make: TBar;",
                    1
                )
            ),
            vec![],
        ),
        (
            "factory typer",
            format!("{PAS}{run} tBOX.MAKE().piNG(); end;\nend."),
            vec!["TBar::Ping"],
        ),
        (
            "bare chain",
            format!("{PAS}{run} tBox.Make.Ping; end;\nend."),
            vec!["TBar::Ping"],
        ),
        (
            "direct typecast",
            format!("{PAS}{run} TBar(obj).Ping(); end;\nend."),
            vec!["TBar::Ping"],
        ),
        (
            "constructor",
            format!("{PAS}{run} TBox.Create().Own(); end;\nend."),
            vec!["TBox::Own"],
        ),
        (
            "parameter and local",
            format!("{PAS}{run} b.Ping; t.Own; end;\nend."),
            vec!["TBar::Ping", "TBox::Own"],
        ),
        (
            "complete bodies in incomplete unit",
            format!("{PAS}{run} b.Ping; end;\n"),
            vec!["TBar::Ping"],
        ),
        (
            "property read not invocation",
            format!("{PAS}{run} obj := b.Ping; end;\nend."),
            vec![],
        ),
        (
            "wrong instance method",
            format!("{PAS}{run} tBox.Make.Own; end;\nend."),
            vec![],
        ),
        (
            "args not niladic",
            format!("{PAS}{run} tBox.Create(1).Own(); end;\nend."),
            vec![],
        ),
        (
            "receiver shadow",
            format!("{PAS}procedure Run(TBox: TDecoy); begin TBox.Make().Ping(); end;\nend."),
            vec![],
        ),
        (
            "not a downcast",
            format!("{PAS}procedure Run(i: Integer); begin TBar(i).Ping(); end;\nend."),
            vec![],
        ),
        (
            "overloaded target",
            format!(
                "{}{run} b.Ping; end;\nend.",
                PAS.replacen(
                    "procedure Ping;",
                    "procedure Ping; procedure Ping(n: Integer);",
                    1
                )
            ),
            vec![],
        ),
        (
            "property with same spelling",
            format!(
                "{}{run} b.Ping; end;\nend.",
                PAS.replacen(
                    "procedure Ping;",
                    "procedure Ping; property Ping: Integer read Other;",
                    1
                )
            ),
            vec![],
        ),
        (
            "overloaded typed variable",
            format!("{PAS}procedure Run(b: TBar; b: TDecoy); begin b.Ping; end;\nend."),
            vec![],
        ),
        (
            "with is opaque",
            format!("{PAS}{run} with obj do b.Ping; end;\nend."),
            vec![],
        ),
        (
            "conditional compilation",
            format!("{PAS}{run} {{$IFDEF ENABLE}}b.Ping;{{$ENDIF}} end;\nend."),
            vec![],
        ),
    ] {
        fs::write(d.path().join("sample.pas"), src).unwrap();
        index(&mut st, d.path(), "p", &Default::default())
            .unwrap_or_else(|e| panic!("{label}: {e:#}"));
        let expected = want
            .iter()
            .map(|t| ("Run".to_owned(), t.to_string()))
            .collect::<Vec<_>>();
        assert_eq!(
            calls(
                &st.snapshot("p").unwrap().unwrap(),
                "pascal-local-declared-receiver"
            ),
            expected,
            "{label}"
        );
    }
}
#[test]
fn local_proofs_retract_after_scip_takeover() {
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
    let root = d.path().join("src");
    fs::create_dir(&root).unwrap();
    let entries = [
        (
            "unit.pas",
            format!("{PAS}procedure Run(b:TBar);begin b.Ping;end;\nend."),
        ),
        (
            "main.go",
            format!("{GO}func caller(){{f,_:=With(Config{{}}); f.Build()}}"),
        ),
    ];
    for (p, s) in &entries {
        fs::write(root.join(p), s).unwrap();
    }
    let mut st = Store::memory().unwrap();
    index(&mut st, &root, "r", &Default::default()).unwrap();
    let check = |s: &Snapshot, count| {
        for basis in [
            "pascal-local-declared-receiver",
            "go-unpacked-declared-result",
        ] {
            assert_eq!(calls(s, basis).len(), count, "{basis}")
        }
    };
    check(&st.snapshot("r").unwrap().unwrap(), 1);
    let scip = d.path().join("x.scip");
    fs::write(
        &scip,
        Idx {
            docs: entries
                .into_iter()
                .map(|(p, s)| Doc {
                    path: p.into(),
                    text: s,
                    enc: 1,
                })
                .collect(),
        }
        .encode_to_vec(),
    )
    .unwrap();
    let rep = index(
        &mut st,
        &root,
        "r",
        &IndexOptions {
            scip: vec![scip],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(rep.reused, 2);
    check(&st.snapshot("r").unwrap().unwrap(), 0);
}
