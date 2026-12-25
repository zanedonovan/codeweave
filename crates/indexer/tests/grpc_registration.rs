use cg_core::{Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use tempfile::tempdir;
const FILES: &[(&str, &str)] = &[
    ("go.mod", include_str!("fixtures/grpc_registration/go.mod")),
    (
        "bankpb/bank.pb.go",
        include_str!("fixtures/grpc_registration/bankpb/bank.pb.go"),
    ),
    (
        "bankpb/bank_grpc.pb.go",
        include_str!("fixtures/grpc_registration/bankpb/bank_grpc.pb.go"),
    ),
    (
        "keeper/server.go",
        include_str!("fixtures/grpc_registration/keeper/server.go"),
    ),
    (
        "app/register.go",
        include_str!("fixtures/grpc_registration/app/register.go"),
    ),
];
const API: &str = "bankpb/bank_grpc.pb.go";
const IMPL: &str = "keeper/server.go";
const REG: &str = "app/register.go";
fn put(p: &Path, f: &str, s: &str) {
    let v = p.join(f);
    fs::create_dir_all(v.parent().unwrap()).unwrap();
    fs::write(v, s).unwrap()
}
fn seed(p: &Path) {
    for (f, s) in FILES {
        put(p, f, s)
    }
}
fn change(p: &Path, f: &str, old: &str, new: &str) {
    let s = fs::read_to_string(p.join(f)).unwrap();
    assert!(s.contains(old), "{f} missing {old}");
    put(p, f, &s.replace(old, new))
}
fn snap(p: &Path, db: &mut Store) -> Snapshot {
    index(db, p, "ledger", &IndexOptions::default()).unwrap();
    db.snapshot("ledger").unwrap().unwrap()
}
fn edges(s: &Snapshot) -> BTreeSet<(String, String)> {
    edges_at(s, 11)
}
fn edges_at(s: &Snapshot, registration_line: u32) -> BTreeSet<(String, String)> {
    let id = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect::<BTreeMap<_, _>>();
    let mut result = BTreeSet::new();
    for e in s.files.iter().flat_map(|f| &f.edges) {
        let Some(a) = id.get(&e.source) else { continue };
        let Some(b) = id.get(&e.target) else { continue };
        if e.kind == "registered_implementation" {
            assert_eq!(e.metadata["synthesizedBy"], "go-grpc-registration");
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.metadata["registeredAt"], format!("app/register.go:{registration_line}"));
            assert_eq!(e.metadata["registrationColumn"], 1);
            assert_eq!(e.metadata["service"], "ledger.bank.v1.Msg");
            assert_eq!(a.file_path, API);
            assert_eq!(a.kind, "function");
            assert_eq!(b.file_path, IMPL);
            assert_eq!(b.kind, "method");
            result.insert((a.name.clone(), b.name.clone()));
        }
        assert!(
            !(a.file_path == API && b.file_path == IMPL && e.kind == "calls"),
            "the fallback/adapter is not a direct caller of a chosen server method"
        );
    }
    result
}
fn expect() -> BTreeSet<(String, String)> {
    ["Send", "MultiSend"]
        .into_iter()
        .map(|m| (format!("_Msg_{m}_Handler"), m.into()))
        .collect()
}
#[test]
fn registered_unary_service_uses_real_descriptor_and_normalized_message_types_not_fallback_calls() {
    let t = tempdir().unwrap();
    let p = t.path();
    seed(p);
    put(
        p,
        "decoy/server.go",
        &fs::read_to_string(p.join(IMPL))
            .unwrap()
            .replace("package keeper", "package decoy"),
    );
    let mut db = Store::memory().unwrap();
    let s = snap(p, &mut db);
    assert_eq!(edges(&s), expect());
    for name in ["Send", "MultiSend"] {
        let args = serde_json::json!({"symbol":name,"file":IMPL,"depth":1});
        let impact = db.query(Some("ledger"), "impact", &args).unwrap();
        assert_eq!(impact["root"]["name"], name);
        assert!(impact["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "registered_implementation"));
        let callers = db.query(Some("ledger"), "callers", &args).unwrap();
        assert!(!callers["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "registered_implementation"));
    }
    let before = s.revision;
    change(
        p,
        REG,
        "pb.RegisterMsgServer(registrar, &handlers.Server{})",
        "// not installed",
    );
    let lost = snap(p, &mut db);
    assert_ne!(before, lost.revision);
    assert!(edges(&lost).is_empty());
    seed(p);
    assert_eq!(edges(&snap(p, &mut db)), expect());
}
#[test]
fn wrong_registrar_descriptor_import_message_or_declaration_abstain() {
    for (label, file, old, new) in [
        (
            "foreign registrar",
            REG,
            "google.golang.org/grpc",
            "example.test/imitation/grpc",
        ),
        (
            "wrong service",
            REG,
            "RegisterMsgServer",
            "RegisterOtherServer",
        ),
        (
            "wrong declared server",
            REG,
            "&handlers.Server{}",
            "&handlers.Other{}",
        ),
        (
            "wrong SDK descriptor",
            API,
            "grpc.ServiceDesc{",
            "lookalike.ServiceDesc{",
        ),
        (
            "descriptor points to wrong handler",
            API,
            "Handler:    _Msg_Send_Handler",
            "Handler:    _Msg_MultiSend_Handler",
        ),
        (
            "fake typed assertion",
            API,
            "srv.(MsgServer).Send(ctx, in)",
            "srv.(FakeServer).Send(ctx, in)",
        ),
        (
            "fake registrar body",
            API,
            "s.RegisterService(&Msg_ServiceDesc, srv)",
            "s.RegisterService(&Other_ServiceDesc, srv)",
        ),
        (
            "dead registrar registration",
            API,
            "s.RegisterService(&Msg_ServiceDesc, srv)",
            "if false { s.RegisterService(&Msg_ServiceDesc, srv) }",
        ),
        (
            "incompatible request",
            IMPL,
            "req *pb.Transfer",
            "req *pb.Receipt",
        ),
        (
            "incompatible response",
            IMPL,
            "(*pb.Receipt, error)",
            "(*pb.Transfer, error)",
        ),
        (
            "wrong package with identical names",
            IMPL,
            "example.test/ledger/bankpb",
            "example.test/other/bankpb",
        ),
        (
            "unproven embedding",
            IMPL,
            "pb.UnimplementedMsgServer",
            "pb.UnimplementedOtherServer",
        ),
        (
            "module dependency absent",
            "go.mod",
            "google.golang.org/grpc v1.66.2",
            "example.test/fake v1.66.2",
        ),
    ] {
        let t = tempdir().unwrap();
        let p = t.path();
        seed(p);
        change(p, file, old, new);
        assert!(
            edges(&snap(p, &mut Store::memory().unwrap())).is_empty(),
            "{label}"
        );
    }
}
#[test]
fn ambiguous_duplicate_registration_and_go_module_authority_cannot_create_a_unique_registry() {
    for scenario in [
        "site",
        "implementation",
        "packages",
        "replace",
        "go-work",
        "vendor",
    ] {
        let t = tempdir().unwrap();
        let p = t.path();
        seed(p);
        let mut db = Store::memory().unwrap();
        let good = snap(p, &mut db);
        assert_eq!(edges(&good), expect());
        match scenario {
            "site" => put(
                p,
                "app/other.go",
                &fs::read_to_string(p.join(REG))
                    .unwrap()
                    .replace("func Wire()", "func Other()"),
            ),
            "implementation" => put(
                p,
                "keeper/duplicate.go",
                &fs::read_to_string(p.join(IMPL)).unwrap(),
            ),
            "packages" => put(
                p,
                "keeper/foreign.go",
                "package unrelated\ntype Fake struct{}\n",
            ),
            "replace" => {
                let v = fs::read_to_string(p.join("go.mod")).unwrap();
                put(
                    p,
                    "go.mod",
                    &(v + "\nreplace google.golang.org/grpc => ./foreign\n"),
                )
            }
            "go-work" => put(p, "go.work", "go 1.22\nuse .\n"),
            "vendor" => put(p, "vendor/modules.txt", "# unknown vendored dependency"),
            _ => unreachable!(),
        }
        let blocked = snap(p, &mut db);
        assert_ne!(good.revision, blocked.revision);
        assert!(edges(&blocked).is_empty(), "{scenario}");
    }
}
#[test]
fn literal_vendor_fallback_methods_are_not_real_implementation_calls() {
    for raw in [
        include_str!("fixtures/grpc_registration_raw/original.json"),
        include_str!("fixtures/grpc_registration_raw/generated_only.json"),
    ] {
        let t = tempdir().unwrap();
        let p = t.path();
        for (f, s) in serde_json::from_str::<BTreeMap<String, String>>(raw).unwrap() {
            put(p, &f, &s)
        }
        let s = snap(p, &mut Store::memory().unwrap());
        assert!(edges(&s).is_empty());
        let refs = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, n))
            .collect::<BTreeMap<_, _>>();
        assert!(!s
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .any(|e| e.kind == "calls"
                && refs[&e.source].file_path == "tx_grpc.pb.go"
                && refs[&e.target].file_path == "msg_server.go"));
    }
}
#[test]
fn compiler_covered_registration_descriptor_or_concrete_method_block_source_augmentation() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        position_encoding: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        documents: Vec<Doc>,
    }
    for name in [REG, IMPL, API, "bankpb/bank.pb.go"] {
        let t = tempdir().unwrap();
        let root = t.path().join("repo");
        seed(&root);
        let mut db = Store::memory().unwrap();
        assert_eq!(edges(&snap(&root, &mut db)), expect());
        let path = t.path().join("test.scip");
        fs::write(
            &path,
            Idx {
                documents: vec![Doc {
                    path: name.into(),
                    text: fs::read_to_string(root.join(name)).unwrap(),
                    position_encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        index(
            &mut db,
            &root,
            "ledger",
            &IndexOptions {
                scip: vec![path],
                ..Default::default()
            },
        )
        .unwrap();
        let s = db.snapshot("ledger").unwrap().unwrap();
        assert!(edges(&s).is_empty(), "{name}");
    }
}
#[test]
fn exported_service_desc_additional_access_retracts_navigation_before_registration() {
    for (path,mutation) in [
        ("bankpb/edit.go","package bankpb\nfunc init() { Msg_ServiceDesc.Methods=nil }\n"),
        ("app/edit.go","package app\nimport pb \"example.test/ledger/bankpb\"\nfunc init() { pb.Msg_ServiceDesc.Methods=nil }\n"),
        ("app/edit.go","package app\nimport pb \"example.test/ledger/bankpb\"\nvar escaped = &pb.Msg_ServiceDesc\n"),
        ("bankpb/builtin.go","package bankpb\ntype error = string\n"),
        ("keeper/builtin.go","package keeper\ntype error = string\n"),
    ] {
        let t=tempdir().unwrap();let p=t.path();seed(p);
        let mut db=Store::memory().unwrap();
        assert_eq!(edges(&snap(p,&mut db)),expect());
        put(p,path,mutation);
        assert!(edges(&snap(p,&mut db)).is_empty(),"{mutation}");
        fs::remove_file(p.join(path)).unwrap();
        put(p,"decoy/local.go","package decoy\nvar Msg_ServiceDesc = 1\n");
        assert_eq!(edges(&snap(p,&mut db)),expect());
    }
}

#[test]
fn explicit_local_concrete_registration_reuses_the_same_unary_authority() {
    const CALL: &str = "pb.RegisterMsgServer(registrar, &handlers.Server{})";
    let t = tempdir().unwrap();
    let p = t.path();
    seed(p);
    let original = fs::read_to_string(p.join(REG)).unwrap();
    assert_eq!(original.matches(CALL).count(), 1);
    let mut warm = Store::memory().unwrap();
    assert_eq!(edges(&snap(p, &mut warm)), expect());
    for binding in [
        "implementation := &handlers.Server{}",
        "var implementation = &handlers.Server{}",
        "var implementation *handlers.Server = &handlers.Server{}",
    ] {
        let reg = original.replace(
            CALL,
            &format!("{binding}\n\tpb.RegisterMsgServer(registrar, implementation)"),
        );
        put(p, REG, &reg);
        let got = snap(p, &mut warm);
        assert_eq!(edges_at(&got, 12), expect(), "{binding}");
        assert_eq!(got, snap(p, &mut Store::memory().unwrap()), "warm/fresh {binding}");
        assert!(warm.raw_cache("ledger").unwrap().iter().all(|(_, f)| f
            .edges
            .iter()
            .all(|e| e.kind != "registered_implementation")));
        let same = index(&mut warm, p, "ledger", &IndexOptions::default()).unwrap();
        assert!(!same.published);
        assert_eq!(same.revision, got.revision);
    }

    let good = original.replace(
        CALL,
        "implementation := &handlers.Server{}\n\tpb.RegisterMsgServer(registrar, implementation)",
    );
    // Every refusal follows a qualified, nonvacuous registration.
    for ambiguous in [
        "implementation := makeServer()\n\tpb.RegisterMsgServer(registrar, implementation)",
        "var implementation pb.MsgServer = &handlers.Server{}\n\tpb.RegisterMsgServer(registrar, implementation)",
        "var implementation *handlers.Other = &handlers.Server{}\n\tpb.RegisterMsgServer(registrar, implementation)",
        "implementation := &handlers.Server{}\n\tpb.RegisterMsgServer(registrar, different)",
        "implementation := &handlers.Server{}\n\timplementation = other\n\tpb.RegisterMsgServer(registrar, implementation)",
        "implementation, unused := &handlers.Server{}, 0\n\tpb.RegisterMsgServer(registrar, implementation)",
        "handlers := &handlers.Server{}\n\tpb.RegisterMsgServer(registrar, handlers)",
        "var implementation *handlers.Server\n\tpb.RegisterMsgServer(registrar, implementation)",
        "implementation := &handlers.Server{Other: value}\n\tpb.RegisterMsgServer(registrar, implementation)",
        "implementation := new(handlers.Server)\n\tpb.RegisterMsgServer(registrar, implementation)",
        "var (\n\t\timplementation = &handlers.Server{}\n\t)\n\tpb.RegisterMsgServer(registrar, implementation)",
        "implementation := &handlers.Server{}\n\tif enabled { pb.RegisterMsgServer(registrar, implementation) }",
        "implementation := &handlers.Server{}\n\tgo pb.RegisterMsgServer(registrar, implementation)",
        "implementation := &handlers.Server{}\n\tdefer pb.RegisterMsgServer(registrar, implementation)",
    ] {
        put(p, REG, &good);
        assert_eq!(edges_at(&snap(p, &mut warm), 12), expect());
        put(p, REG, &original.replace(CALL, ambiguous));
        let got = snap(p, &mut warm);
        assert!(edges_at(&got, 12).is_empty(), "{ambiguous}");
        assert_eq!(got, snap(p, &mut Store::memory().unwrap()));
    }
    put(p, REG, &good);
    assert_eq!(edges_at(&snap(p, &mut warm), 12), expect());

    // Direct syntax is still required: a sole call nested in a go/defer
    // statement is not a direct ordered registration.
    for prefix in ["go ", "defer "] {
        put(p, REG, &original);
        assert_eq!(edges(&snap(p, &mut warm)), expect());
        put(p, REG, &original.replace(CALL, &format!("{prefix}{CALL}")));
        assert!(edges(&snap(p, &mut warm)).is_empty());
    }
    put(p, REG, &good);
    assert_eq!(edges_at(&snap(p, &mut warm), 12), expect());

    // A second explicit registration is still ambiguous: do not convert
    // either a direct site or the new local binding into unique authority.
    put(p, "app/other.go", &original.replace("func Wire()", "func OtherWire()"));
    assert!(edges_at(&snap(p, &mut warm), 12).is_empty());
    fs::remove_file(p.join("app/other.go")).unwrap();
    assert_eq!(edges_at(&snap(p, &mut warm), 12), expect());

    put(p, REG, &original);
    assert_eq!(edges(&snap(p, &mut warm)), expect());
}
