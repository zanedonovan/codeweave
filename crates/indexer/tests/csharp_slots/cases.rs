use super::*;
const SOURCE: &str = include_str!("../fixtures/csharp-slots/original.json");
type Slot = (String, String, String, u32, u32);
/// Check all ordinary reference edges, not only the new bridge's attribution:
/// a short-name fallback must not undo its source/scope veto.
fn refs(s: &Snapshot, p: &str, ty: &str) -> BTreeSet<Slot> {
    let nodes: BTreeMap<_, _> = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect();
    s.files
        .iter()
        .filter(|f| f.path == p)
        .flat_map(|f| &f.edges)
        .filter(|e| e.kind == "references")
        .filter_map(|e| {
            let a = nodes.get(&e.source)?;
            let b = nodes.get(&e.target)?;
            (b.name == ty).then(|| {
                (
                    a.name.clone(),
                    b.file_path.clone(),
                    b.kind.clone(),
                    e.line.unwrap(),
                    e.column.unwrap(),
                )
            })
        })
        .collect()
}
#[test]
fn original_signature_slots_have_their_real_owners_kinds_and_coordinates() {
    let d = tempdir().unwrap();
    let p = d.path();
    seed(p, SOURCE);
    let mut db = Store::memory().unwrap();
    let s = snap(p, &mut db);
    let at = |owner: &str, row, col| (owner.to_owned(), "Dtos.cs".into(), "class".into(), row, col);
    assert_eq!(
        refs(&s, "Service.cs", "SessionInfoDto"),
        BTreeSet::from([
            at("Build", 5, 9),
            at("Build", 5, 44),
            at("BuildAsync", 6, 14),
            at("Latest", 7, 9)
        ])
    );
    assert_eq!(
        refs(&s, "Service.cs", "UserDto"),
        BTreeSet::from([
            at("Build", 5, 30),
            at("BuildAsync", 6, 41),
            at("_cached", 8, 10)
        ])
    );
    for (name, k, col) in [("IRepo", "interface", 33), ("ICache", "class", 76)] {
        assert_eq!(
            refs(&s, "OrderService.cs", name),
            BTreeSet::from([(
                "OrderService".into(),
                "Contracts.cs".into(),
                k.into(),
                2,
                col
            )])
        );
    }
}
#[test]
fn namespace_arity_type_shadows_partial_and_scope_changes_do_not_manufacture_references() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    put(p, "A/A.csproj", "<Project/>");
    put(
        p,
        "A/Lib/Defs.cs",
        "namespace N; public record Box(int X); public interface IBox<T> {}",
    );
    put(p,"A/Use.cs","using System.Collections.Generic; namespace N; public class U { public IEnumerable<Box> P {get;} public IBox<int> T {get;} }");
    put(p, "A/Decoy.cs", "namespace Other; public class Box {}");
    let base = snap(p, &mut db);
    assert_eq!(refs(&base, "A/Use.cs", "Box").len(), 1);
    assert_eq!(refs(&base, "A/Use.cs", "IBox").len(), 1);
    put(p, "A/Lib/Inner.csproj", "<Project/>");
    let split = snap(p, &mut db);
    assert_ne!(split.revision, base.revision);
    assert!(refs(&split, "A/Use.cs", "Box").is_empty());
    let fresh = snap(p, &mut Store::memory().unwrap());
    assert_eq!(split.files, fresh.files);
    fs::remove_file(p.join("A/Lib/Inner.csproj")).unwrap();
    put(p, "A/Dup.cs", "namespace N; public partial class Box {}");
    assert!(refs(&snap(p, &mut db), "A/Use.cs", "Box").is_empty());
    fs::remove_file(p.join("A/Dup.cs")).unwrap();
    for body in [
        "namespace N; public class U { public Other.Box M()=>default; }",
        "using Box=Other.Box; namespace N; public class U { public Box M()=>default; }",
        "namespace N; public class U<Box> {public Box M()=>default;}",
        "namespace N; public class U {public Box M<Box>()=>default;}",
        "namespace N; public class U { private class Box {} private Box M()=>default; }",
        "namespace N; public class U {public Box<int> M()=>default; }",
        "namespace N; public class Outer {private class Hidden {public Box M()=>default;}}",
    ] {
        put(p, "A/Use.cs", body);
        let got = refs(&snap(p, &mut db), "A/Use.cs", "Box");
        assert!(got.is_empty(), "{body}: {got:?}");
    }
    put(
        p,
        "A/Use.cs",
        "namespace N; public class U {public Box P {get;}}",
    );
    put(
        p,
        "A/Opaque.cs",
        "namespace N;\n#if EXTRA\npublic partial class Box {}\n#endif\n",
    );
    assert!(refs(&snap(p, &mut db), "A/Use.cs", "Box").is_empty());
    fs::remove_file(p.join("A/Opaque.cs")).unwrap();
    put(p, "A/Lib/Defs.cs", "namespace N; internal class Box {}");
    assert!(refs(&snap(p, &mut db), "A/Use.cs", "Box").is_empty());
    put(p, "A/Lib/Defs.cs", "namespace N; public class Box {}");
    assert_eq!(refs(&snap(p, &mut db), "A/Use.cs", "Box").len(), 1);
}
#[test]
fn same_file_qualified_or_generic_shadow_does_not_slip_through_bare_name_fallback() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    put(p,"Use.cs","namespace N; public class Box {} public class U {public Box Valid()=>default; public Other.Box Foreign()=>default; public Box Generic<Box>()=>default;}");
    let got = refs(&snap(p, &mut db), "Use.cs", "Box");
    assert_eq!(
        got.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(),
        ["Valid"],
        "{got:?}"
    );
}
#[test]
fn compiler_owned_provider_or_consumer_is_never_reclassified_by_the_type_slot_bridge() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
    }
    #[derive(Clone, PartialEq, Message)]
    struct I {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    for path in ["Dtos.cs", "Service.cs"] {
        let d = tempdir().unwrap();
        let p = d.path().join("repo");
        seed(&p, SOURCE);
        let mut db = Store::memory().unwrap();
        let blob = d.path().join("synthetic.scip");
        fs::write(
            &blob,
            I {
                docs: vec![Doc {
                    path: path.into(),
                    text: fs::read_to_string(p.join(path)).unwrap(),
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
                scip: vec![blob],
                ..Default::default()
            },
        )
        .unwrap();
        let s = db.snapshot("med").unwrap().unwrap();
        assert!(
            refs(&s, "Service.cs", "SessionInfoDto").is_empty(),
            "{path}"
        );
    }
}
#[test]
fn sibling_global_alias_withholds_source_type_navigation_until_removed() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    put(p, "Types.cs", "public class Box {}");
    put(p, "Other.cs", "namespace Other; public class Box {}");
    put(
        p,
        "Use.cs",
        "public class Host {public Box Get()=>default;}",
    );
    let baseline = snap(p, &mut db);
    assert_eq!(refs(&baseline, "Use.cs", "Box").len(), 1);
    put(p, "Usings.cs", "global using Box=Other.Box;");
    assert!(refs(&snap(p, &mut db), "Use.cs", "Box").is_empty());
    fs::remove_file(p.join("Usings.cs")).unwrap();
    assert_eq!(snap(p, &mut db).files, baseline.files);
}
