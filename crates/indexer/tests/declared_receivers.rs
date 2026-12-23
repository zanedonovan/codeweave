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

#[test]
fn typescript_declared_parameter_property_receiver_is_scoped_and_retracts() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    let src="import {Read as Local} from './impl';\nexport class Client {\n constructor(private readonly svc: Local) {}\n run() { return this.svc.go() }\n}\n";
    fs::write(d.path().join("client.ts"), src).unwrap();
    fs::write(
        d.path().join("impl.ts"),
        "export class Read { go(){return 1} }",
    )
    .unwrap();
    fs::write(
        d.path().join("decoy.ts"),
        "export class Read { go(){return 2} }",
    )
    .unwrap();
    let mut read = |s: &str| {
        fs::write(d.path().join("client.ts"), s).unwrap();
        index(&mut st, d.path(), "r", &IndexOptions::default()).unwrap();
        let g = st.snapshot("r").unwrap().unwrap();
        let nodes: std::collections::BTreeMap<_, _> = g
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (n.id.as_str(), n))
            .collect();
        g.files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "ts-readonly-parameter-property")
            .map(|e| {
                assert_eq!(e.metadata["runtimeVerified"], false);
                assert_eq!(e.kind, "calls");
                let s = nodes[e.source.as_str()];
                let t = nodes[e.target.as_str()];
                (
                    s.qualified_name.clone(),
                    t.file_path.clone(),
                    t.qualified_name.clone(),
                    e.line,
                    e.column,
                )
            })
            .collect::<Vec<_>>()
    };
    let expected = vec![(
        "Client::run".into(),
        "impl.ts".into(),
        "Read::go".into(),
        Some(4),
        Some(25),
    )];
    assert_eq!(read(src), expected);
    for changed in [
        src.replace("run()", "run(this: {svc: Local})"),
        src.replace("readonly ", ""),
        src.replace("this.svc.go()", "this.svc?.go()"),
        src.replace("return this.svc.go()", "return () => this.svc.go()"),
        src.replace("class Client {", "class Client<Local> {"),
        src.replace("import {Read", "import type {Read"),
        src.replace("from './impl'", "from 'outside'"),
    ] {
        assert!(read(&changed).is_empty());
    }
    assert_eq!(read(src), expected);
}

#[test]
fn go_interface_assignment_records_declaration_dependency_not_call() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    fs::create_dir(d.join("codec")).unwrap();
    fs::write(d.join("go.mod"), "module example.com/proj\n\ngo 1.21\n").unwrap();
    let api="package codec\n\ntype Core interface {\n\tMarshal(v any) ([]byte, error)\n}\n\nvar API Core\n";
    let imp="package codec\n\ntype jsonApi struct{}\n\nfunc (j jsonApi) Marshal(v any) ([]byte, error) { return nil, nil }\n\nfunc init() { API = jsonApi{} }\n";
    let mut store = Store::memory().unwrap();
    let known = |s: &mut Store| {
        cg_indexer::index(s, d, "iface", &Default::default()).unwrap();
        let snapshot = s.snapshot("iface").unwrap().unwrap();
        let nodes = snapshot
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (n.id.as_str(), (n.name.clone(), n.file_path.clone())))
            .collect::<std::collections::BTreeMap<_, _>>();
        snapshot
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "go-package-interface-initializer")
            .map(|e| {
                assert_eq!(e.kind, "references");
                assert_eq!(e.metadata["assignmentPath"], "codec/json.go");
                assert_eq!(e.metadata["assignmentLine"], 7);
                (
                    nodes[&*e.source].clone(),
                    nodes[&*e.target].clone(),
                    e.kind.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    fs::write(d.join("codec/api.go"), api).unwrap();
    fs::write(d.join("codec/json.go"), imp).unwrap();
    let first = known(&mut store);
    assert_eq!(
        first,
        vec![(
            ("API".into(), "codec/api.go".into()),
            ("jsonApi".into(), "codec/json.go".into()),
            "references".into()
        )]
    );
    for s in [
        imp.replace("([]byte, error)", "([]string, error)"),
        imp.replace("(j jsonApi)", "(j *jsonApi)"),
        imp.replace(
            "func init() { API = jsonApi{} }",
            "func run() { API = jsonApi{} }",
        ),
        imp.replace("API = jsonApi{}", "API := jsonApi{}"),
        imp.replace("API = jsonApi{}", "API = jsonApi{}; API = nil"),
        format!("{imp}\nfunc other() {{ _ = &API }}\n"),
        format!("{imp}\nfunc other() {{ _ = &(API) }}\n"),
        format!("{imp}\nfunc other() {{ (API) = nil }}\n"),
        format!("{imp}\ntype any struct {{}}\n"),
        format!("//go:build optional\n\n{imp}"),
        format!("{imp}\nfunc (j jsonApi) Marshal(v any) ([]byte, error) {{ return nil, nil }}\n"),
    ] {
        fs::write(d.join("codec/json.go"), s).unwrap();
        assert!(known(&mut store).is_empty());
    }
    fs::write(d.join("codec/json.go"), imp).unwrap();
    let mut fresh = Store::memory().unwrap();
    assert_eq!(known(&mut store), known(&mut fresh));
    let proof = d.join("authority.scip");
    for selected in ["codec/api.go", "codec/json.go"] {
        let mut bytes = vec![0x12, 2 + selected.len() as u8, 0x0a, selected.len() as u8];
        bytes.extend(selected.as_bytes());
        fs::write(&proof, bytes).unwrap();
        let mut covered = Store::memory().unwrap();
        cg_indexer::index(
            &mut covered,
            d,
            "iface",
            &IndexOptions {
                scip: vec![proof.clone()],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!covered
            .snapshot("iface")
            .unwrap()
            .unwrap()
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .any(|e| e.metadata["basis"] == "go-package-interface-initializer"));
    }
}
