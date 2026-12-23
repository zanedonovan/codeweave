use cg_core::{Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use tempfile::tempdir;
const ORIG: &str = include_str!("fixtures/mediatr/original.json");
const CLEAN: &str = include_str!("fixtures/mediatr/clean.json");
fn put(p: &Path, file: &str, s: &str) {
    let f = p.join(file);
    fs::create_dir_all(f.parent().unwrap()).unwrap();
    fs::write(f, s).unwrap()
}
fn seed(p: &Path, json: &str) {
    for (f, s) in serde_json::from_str::<BTreeMap<String, String>>(json).unwrap() {
        put(p, &f, &s)
    }
}
fn fix(p: &Path) {
    let s = fs::read_to_string(p.join("ThingsController.cs"))
        .unwrap()
        .replace("ISender", "IMediator");
    put(p, "ThingsController.cs", &s)
}
fn snap(p: &Path, db: &mut Store) -> Snapshot {
    index(db, p, "med", &Default::default()).unwrap();
    db.snapshot("med").unwrap().unwrap()
}
type Row = (String, String, String, String);
fn row(a: &str, b: &str, c: &str, d: &str) -> Row {
    (a.into(), b.into(), c.into(), d.into())
}
fn edges(s: &Snapshot) -> BTreeSet<Row> {
    let nodes = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect::<BTreeMap<_, _>>();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["synthesizedBy"] == "mediatr-dispatch")
        .map(|e| {
            let (a, b) = (nodes[&e.source], nodes[&e.target]);
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.kind, "calls");
            assert_eq!(b.name, "Handle");
            assert!(e.line.is_some_and(|l| a.start_line <= l && l <= a.end_line));
            assert_eq!(e.metadata["dispatchAt"], e.metadata["registeredAt"]);
            (
                a.name.clone(),
                b.file_path.clone(),
                e.metadata["messageType"].as_str().unwrap().into(),
                e.metadata["operation"].as_str().unwrap().into(),
            )
        })
        .collect()
}
fn orig_counts(s: &Snapshot) -> BTreeSet<String> {
    edges(s).into_iter().map(|r| r.0).collect()
}
fn expected(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|s| s.to_string()).collect()
}
#[test]
fn original_fixture_respects_vendor_receiver_then_recovers_four_with_imediator() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    seed(p, CLEAN);
    assert!(edges(&snap(p, &mut db)).is_empty());
    seed(p, ORIG);
    assert_eq!(
        orig_counts(&snap(p, &mut db)),
        expected(&["GetThings", "Create", "Delete"])
    );
    fix(p);
    assert_eq!(
        orig_counts(&snap(p, &mut db)),
        expected(&["GetThings", "Create", "Delete", "Notify"])
    );
    let f = p.join("Handlers.cs");
    let h = fs::read_to_string(&f).unwrap();
    fs::write(
        &f,
        h.replace(
            "Handle(GetThingsQuery request",
            "Handle(CreateThingCommand request",
        ),
    )
    .unwrap();
    assert_eq!(
        orig_counts(&snap(p, &mut db)),
        expected(&["Create", "Delete", "Notify"])
    );
    fs::remove_file(f).unwrap();
    assert!(edges(&snap(p, &mut db)).is_empty());
}
const SOURCE: &str = r#"namespace App { using Med = global::MediatR; using Req = Data.Envelope<int>;
public class Front {
 private readonly Med.IMediator bus;
 public void Good(){ this.bus.Send(new Req()); }
 public void Typed(Req msg){ bus.Send(msg); }
 public void WrongPackage(Fake.ISender foo){foo.Send(new Req());}
 public void WrongOperation(Med.IPublisher foo){foo.Send(new Req());}
 public void WrongArg(){ bus.Send(new Data.Envelope<string>()); }
 public void Shadowed(Fake.ISender bus){bus.Send(new Req());}
 public void ThisIsField(Fake.ISender bus){this.bus.Send(new Req());}
 public void Reassigned(Req arg){arg=Other();bus.Send(arg);}
 public void NestedOnly(){if(true){var x=new Req();}bus.Send(x);}
 public void Imitation(Med.IMediator bus){string note="bus.Send(new Req())"; /* bus.Send(new Req()); */ }
}}
"#;
const TYPES: &str = "namespace Data;\nusing MediatR;\npublic record Envelope<T> : IRequest<int>;\n";
const HANDLER:&str="namespace Handlers;\nusing Med=global::MediatR;\nusing System.Threading;\nusing System.Threading.Tasks;\nusing Msg=Data.Envelope<int>;\npublic class Live : Med.IRequestHandler<Msg,int> {\n public Task<int> Handle(Msg m, CancellationToken c) => default;\n}\n";
#[test]
fn aliases_closed_generic_actual_message_and_source_scope_not_filename_or_global_name() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    put(p, "app/App.csproj", "<Project/>");
    put(p, "app/domain/decl.cs", TYPES);
    put(p, "app/web/client.cs", SOURCE);
    put(p, "app/svc/real.cs", HANDLER);
    put(p, "irrelevant/Other.csproj", "<Project/>");
    put(p, "irrelevant/same.cs", HANDLER);
    let s = snap(p, &mut db);
    let want = BTreeSet::from([
        row(
            "Good",
            "app/svc/real.cs",
            "Data.Envelope<System.Int32>",
            "Send",
        ),
        row(
            "Typed",
            "app/svc/real.cs",
            "Data.Envelope<System.Int32>",
            "Send",
        ),
        row(
            "ThisIsField",
            "app/svc/real.cs",
            "Data.Envelope<System.Int32>",
            "Send",
        ),
    ]);
    assert_eq!(edges(&s), want);
    put(p, "app/svc/embedded.csproj", "<Project/>");
    let split = snap(p, &mut db);
    assert_ne!(split.revision, s.revision);
    assert!(edges(&split).is_empty());
    fs::remove_file(p.join("app/svc/embedded.csproj")).unwrap();
    assert_eq!(edges(&snap(p, &mut db)), want);
    put(p, "app/Another.csproj", "<Project/>");
    assert!(edges(&snap(p, &mut db)).is_empty());
}
#[test]
fn wrong_handler_contract_duplicates_and_response_type_are_not_authority() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    seed(p, ORIG);
    fix(p);
    let h = fs::read_to_string(p.join("Handlers.cs")).unwrap();
    let more = r#"namespace Shop;
 using MediatR;
 using System.Threading;
 using System.Threading.Tasks;
 public class Other : IRequestHandler<GetThingsQuery,ThingsVm>{public Task<ThingsVm> Handle(GetThingsQuery request,CancellationToken c)=>default;}
 public class SecondPublisher : INotificationHandler<ThingDeletedNotification>{public Task Handle(ThingDeletedNotification n,CancellationToken c)=>default;}
 "#;
    put(p, "Other.cs", more);
    let s = snap(p, &mut db);
    assert_eq!(orig_counts(&s), expected(&["Create", "Delete", "Notify"]));
    assert_eq!(edges(&s).iter().filter(|r| r.0 == "Notify").count(), 2);
    fs::remove_file(p.join("Other.cs")).unwrap();
    let wrong = h
        .replace(
            "IRequestHandler<GetThingsQuery, ThingsVm>",
            "Foreign.IRequestHandler<GetThingsQuery, ThingsVm>",
        )
        .replace(
            "IRequestHandler<CreateThingCommand, int>",
            "IRequestHandler<CreateThingCommand, string>",
        )
        .replace(
            "DeleteThingCommand request, CancellationToken",
            "DeleteThingCommand request, Foreign.CancellationToken",
        );
    put(p, "Handlers.cs", &wrong);
    assert_eq!(orig_counts(&snap(p, &mut db)), expected(&["Notify"]));
    put(p, "Handlers.cs", &h);
    put(
        p,
        "fake.cs",
        "namespace MediatR; public interface ISender {} public interface IMediator {}",
    );
    assert!(edges(&snap(p, &mut db)).is_empty());
}
#[test]
fn source_message_and_target_scip_coverage_each_veto_derived_edges() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        encoding: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    for covered in ["ThingsController.cs", "Requests.cs", "Handlers.cs"] {
        let d = tempdir().unwrap();
        let p = d.path().join("repo");
        seed(&p, ORIG);
        let mut db = Store::memory().unwrap();
        assert_eq!(edges(&snap(&p, &mut db)).len(), 3);
        let file = d.path().join("test.scip");
        fs::write(
            &file,
            Idx {
                docs: vec![Doc {
                    path: covered.into(),
                    text: fs::read_to_string(p.join(covered)).unwrap(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        index(
            &mut db,
            &p,
            "med",
            &IndexOptions {
                scip: vec![file],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(edges(&db.snapshot("med").unwrap().unwrap()).is_empty());
    }
}

#[test]
fn actual_publisher_and_alias_handler_link_but_an_incompatible_handle_return_does_not() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    put(
        p,
        "M.cs",
        "namespace D; public record Notice : MediatR.INotification;",
    );
    put(p,"Use.cs","namespace X; public class Front { public void Fire(MediatR.IPublisher bus){bus.Publish(new D.Notice());} }");
    let handler="namespace D; using Handler=MediatR.INotificationHandler<D.Notice>; using Task=System.Threading.Tasks.Task; public class H : Handler {public Task Handle(D.Notice n, System.Threading.CancellationToken c)=>default;}";
    put(p, "H.cs", handler);
    assert_eq!(
        edges(&snap(p, &mut db)),
        BTreeSet::from([row("Fire", "H.cs", "D.Notice", "Publish")])
    );
    put(
        p,
        "H.cs",
        &handler.replace("public Task Handle", "public bool Handle"),
    );
    assert!(edges(&snap(p, &mut db)).is_empty());
}

#[test]
fn return_response_must_match_local_task_does_not_imply_system_task_and_project_global_usings_abstain(
) {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    seed(p, ORIG);
    fix(p);
    let h = fs::read_to_string(p.join("Handlers.cs")).unwrap();
    for source in [
        h.replace("public Task<int> Handle", "public Task<string> Handle"),
        h.replace(
            "public class CreateThingCommandHandler",
            "public abstract class CreateThingCommandHandler",
        ),
    ] {
        put(p, "Handlers.cs", &source);
        assert_eq!(
            orig_counts(&snap(p, &mut db)),
            expected(&["GetThings", "Delete", "Notify"])
        );
    }
    put(p, "Handlers.cs", &h);
    put(p, "UserTask.cs", "namespace Shop; public class Task<T> {}");
    assert_eq!(
        orig_counts(&snap(p, &mut db)),
        expected(&["Delete", "Notify"])
    );
    fs::remove_file(p.join("UserTask.cs")).unwrap();
    put(
        p,
        "Aliases.cs",
        "global using IMediator=MyDifferent.IMediator;",
    );
    assert!(edges(&snap(p, &mut db)).is_empty());
}

#[test]
fn dotted_framework_name_can_be_shadowed_and_global_qualifier_is_distinct() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    seed(p, ORIG);
    put(
        p,
        "Fake.cs",
        "namespace Shop.MediatR; public interface ISender {}",
    );
    let client = r#"namespace Shop.Web; public class Front {public void Fire(MediatR.ISender bus){bus.Send(new global::Shop.CreateThingCommand("s"));}}"#;
    put(p, "ThingsController.cs", client);
    assert!(edges(&snap(p, &mut db)).is_empty());
    put(
        p,
        "ThingsController.cs",
        &client.replace("MediatR.ISender", "global::MediatR.ISender"),
    );
    assert_eq!(orig_counts(&snap(p, &mut db)), expected(&["Fire"]));
}

#[path = "csharp_slots/cases.rs"]
mod declared_slots;

#[test]
fn razor_import_ownership_tracks_scope_shadow_and_fresh_without_executing_a_project() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let mut db = Store::memory().unwrap();
    let page = "<h1>List</h1>\n@code {\n  private CatalogBrand _b = new CatalogBrand();\n}\n";
    put(
        root,
        "Entities/E.cs",
        "namespace App.Entities { public class CatalogBrand {} }",
    );
    put(
        root,
        "Models/M.cs",
        "namespace App.Models { public class CatalogBrand {} }",
    );
    put(root, "Pages/List.razor", page);
    put(root, "Pages/_Imports.razor", "@using App.Models\n");
    fn got(s: &Snapshot) -> Vec<String> {
        let target = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, &n.qualified_name))
            .collect::<BTreeMap<_, _>>();
        s.files
            .iter()
            .filter(|f| f.path == "Pages/List.razor")
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "razor-imported-field-type")
            .map(|e| {
                assert_eq!(
                    (e.kind.as_str(), e.provenance.as_str(), e.line, e.column),
                    ("references", "heuristic", Some(3), Some(10))
                );
                assert_eq!(e.metadata["classpathVerified"], false);
                assert_eq!(e.metadata["runtimeVerified"], false);
                target[&e.target].clone()
            })
            .collect()
    }
    let check = |db: &mut Store, expected: &[&str]| {
        let warm = snap(root, db);
        let fresh = snap(root, &mut Store::memory().unwrap());
        assert_eq!(warm.revision, fresh.revision);
        assert_eq!(got(&warm), got(&fresh));
        assert_eq!(got(&warm), expected);
    };
    check(&mut db, &["App.Models::CatalogBrand"]);
    put(root, "Pages/_Imports.razor", "@using App.Entities\n");
    check(&mut db, &["App.Entities::CatalogBrand"]);
    put(root, "_Imports.razor", "@using App.Models\n");
    check(&mut db, &[]);
    fs::remove_file(root.join("Pages/_Imports.razor")).unwrap();
    check(&mut db, &["App.Models::CatalogBrand"]);
    put(root, "Pages/_Imports.razor", "@namespace Unknown.Pages\n");
    check(&mut db, &[]);
    fs::remove_file(root.join("Pages/_Imports.razor")).unwrap();
    put(
        root,
        "Models/Shadow.cs",
        "namespace Actual.Pages { public class CatalogBrand {} }",
    );
    check(&mut db, &[]);
    put(
        root,
        "Models/Shadow.cs",
        "namespace Actual.Pages { public partial class List { public class CatalogBrand {} } }",
    );
    check(&mut db, &[]);
    put(
        root,
        "Models/Shadow.cs",
        "global using Alias = App.Entities.CatalogBrand;",
    );
    check(&mut db, &[]);
    fs::remove_file(root.join("Models/Shadow.cs")).unwrap();
    put(root, "Pages/Independent.csproj", "<Project/>");
    check(&mut db, &[]);
    fs::remove_file(root.join("Pages/Independent.csproj")).unwrap();
    put(root, "Pages/List.razor", &format!("@*\n{page}*@"));
    check(&mut db, &[]);
    put(
        root,
        "Pages/List.razor",
        "@code {\n private CatalogBrand<int> _b;\n}",
    );
    check(&mut db, &[]);
    put(root, "Pages/List.razor", page);
    check(&mut db, &["App.Models::CatalogBrand"]);
    put(root, "folder-with-dash/BadFolder.razor", page);
    let s = snap(root, &mut db);
    let bad = s
        .files
        .iter()
        .find(|f| f.path == "folder-with-dash/BadFolder.razor")
        .unwrap();
    assert!(!bad
        .edges
        .iter()
        .any(|e| e.metadata["basis"] == "razor-imported-field-type"));
}

#[test]
fn razor_page_import_and_target_must_all_be_non_scip_evidence() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        encoding: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let d = tempdir().unwrap();
    let p = d.path().join("repo");
    let mut db = Store::memory().unwrap();
    put(
        &p,
        "Dto.cs",
        "namespace App.Models { public class CatalogBrand {} }",
    );
    put(
        &p,
        "Pages/List.razor",
        "@code {\n  private CatalogBrand _b;\n}",
    );
    put(&p, "Pages/_Imports.razor", "@using App.Models");
    let count = |s: Snapshot| {
        s.files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "razor-imported-field-type")
            .count()
    };
    assert_eq!(count(snap(&p, &mut db)), 1);
    for name in ["Dto.cs", "Pages/List.razor", "Pages/_Imports.razor"] {
        let scip = d.path().join("doc.scip");
        fs::write(
            &scip,
            Idx {
                docs: vec![Doc {
                    path: name.into(),
                    text: fs::read_to_string(p.join(name)).unwrap(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut separate = Store::memory().unwrap();
        index(
            &mut separate,
            &p,
            "med",
            &IndexOptions {
                scip: vec![scip],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(count(separate.snapshot("med").unwrap().unwrap()), 0);
    }
}
