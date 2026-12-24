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
    put(
        p,
        "A/Use.cs",
        "namespace N; public class U { public Other.Box M()=>default; }",
    );
    let qualified = snap(p, &mut db);
    #[cfg(target_os = "linux")]
    assert_eq!(
        refs(&qualified, "A/Use.cs", "Box"),
        BTreeSet::from([("M".into(), "A/Decoy.cs".into(), "class".into(), 1, 43)])
    );
    #[cfg(not(target_os = "linux"))]
    assert!(refs(&qualified, "A/Use.cs", "Box").is_empty());
    for body in [
        // The local alias spelling collides with N.Box; do not broaden that old guard.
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

const QUALIFIED_DEFS: &str = "namespace N; public record Box(int X); public interface IBox<T> {}";
const QUALIFIED_TARGET: &str = "namespace Other; public class Box {}";
const QUALIFIED_USE: &str = "namespace N; public class Host { public Other.Box M()=>default; }";
const ALIAS_USE: &str =
    "using Alias=Other.Box; namespace N; public class Host { public Alias M()=>default; }";
fn qualified_fixture(p: &Path, body: &str) {
    put(p, "Defs.cs", QUALIFIED_DEFS);
    put(p, "Other.cs", QUALIFIED_TARGET);
    put(p, "Use.cs", body);
}
#[cfg(target_os = "linux")]
fn exact_qualified(s: &Snapshot, p: &str, target: &str, line: u32, col: u32) {
    assert_eq!(
        refs(s, p, "Box"),
        BTreeSet::from([("M".into(), target.into(), "class".into(), line, col)])
    );
    let file = s.files.iter().find(|f| f.path == p).unwrap();
    let call = file.nodes.iter().find(|n| n.name == "M").unwrap();
    let e: Vec<_> = file
        .edges
        .iter()
        .filter(|e| e.source == call.id && e.kind != "contains")
        .collect();
    assert_eq!(e.len(), 1, "{e:?}");
    assert_eq!(e[0].kind, "references");
    assert_eq!(e[0].provenance, "heuristic");
    assert_eq!(e[0].metadata["basis"], "csharp-declared-type-slot");
    assert_eq!(e[0].metadata["runtimeVerified"], false);
    assert_eq!(e[0].metadata["classpathVerified"], false);
    assert_eq!(e[0].metadata["rawOrdinalDomain"], "extractor-references");
    let raw_col = e[0].metadata["rawColumn"].as_u64().unwrap() as u32;
    assert_eq!(
        file.references
            .iter()
            .filter(|r| r.from_node_id == call.id
                && r.reference_kind == "references"
                && r.line == line
                && r.column == raw_col)
            .count(),
        1
    );
}
#[cfg(target_os = "linux")]
#[test]
fn exact_qualified_and_local_alias_slots_preserve_raw_reference_and_terminal_utf16() {
    for (body, raw, raw_col, terminal_col) in
        [(QUALIFIED_USE, "Box", 40, 46), (ALIAS_USE, "Alias", 63, 63)]
    {
        let d = tempdir().unwrap();
        qualified_fixture(d.path(), body);
        let s = snap(d.path(), &mut Store::memory().unwrap());
        exact_qualified(&s, "Use.cs", "Other.cs", 1, terminal_col);
        let file = s.files.iter().find(|f| f.path == "Use.cs").unwrap();
        let expected = cg_extract::extract("Use.cs", body, "csharp").unwrap();
        assert_eq!(file.references, expected.references);
        let e = file
            .edges
            .iter()
            .find(|e| e.metadata["basis"] == "csharp-declared-type-slot")
            .unwrap();
        let ordinal = e.metadata["rawOrdinal"].as_u64().unwrap() as usize;
        assert_eq!(expected.references[ordinal].reference_name, raw);
        assert_eq!(expected.references[ordinal].column, raw_col);

        let owner = file.nodes.iter().find(|n| n.name == "M").unwrap();
        assert_eq!(
            file.references
                .iter()
                .filter(|r| r.from_node_id == owner.id
                    && r.reference_name == raw
                    && r.reference_kind == "references"
                    && r.line == 1
                    && r.column == raw_col)
                .count(),
            1
        );
    }
    let d = tempdir().unwrap();
    let body = "namespace N;\r\npublic class Host { /* 🧪 */ public Other.Box M()=>default; }";
    qualified_fixture(d.path(), body);
    let terminal = body
        .lines()
        .nth(1)
        .unwrap()
        .split("Box")
        .next()
        .unwrap()
        .encode_utf16()
        .count() as u32;
    exact_qualified(
        &snap(d.path(), &mut Store::memory().unwrap()),
        "Use.cs",
        "Other.cs",
        2,
        terminal,
    );
}
#[test]
fn qualified_scope_competitors_and_alias_conflicts_withhold_without_fallback() {
    for (body, rival, target) in [
        (QUALIFIED_USE, "namespace N.Other; public class Something {}", QUALIFIED_TARGET),
        (QUALIFIED_USE, "namespace N; public class Other {}", QUALIFIED_TARGET),
        (QUALIFIED_USE, "namespace Other; public class Box {}", QUALIFIED_TARGET),
        (QUALIFIED_USE, "namespace Other; public class Box<T> {}", "namespace Other; public class Box<T> {}"),
        (QUALIFIED_USE, "namespace Elsewhere; public class Box {}", "namespace Other; internal class Box {}"),
        (QUALIFIED_USE, "namespace Elsewhere; public class Box {}", "namespace Other; public partial class Box {}"),
        ("namespace N; public class Host<Other> {public Other.Box M()=>default;}", "namespace Elsewhere; public class X {}", QUALIFIED_TARGET),
        ("namespace N; public class Host {public Other.Box M<Other>()=>default;}", "namespace Elsewhere; public class X {}", QUALIFIED_TARGET),
        ("namespace N; public class Host {private class Other {public class Box {}} public Other.Box M()=>default;}", "namespace Elsewhere; public class X {}", QUALIFIED_TARGET),
        (ALIAS_USE, "namespace N; public class Alias {}", QUALIFIED_TARGET),
        (ALIAS_USE, "global using Different=Other.Box;", QUALIFIED_TARGET),
        (ALIAS_USE, "#if EXTRA\nusing Different=Other.Box;\n#endif\n", QUALIFIED_TARGET),
    ] {
        let d = tempdir().unwrap();
        qualified_fixture(d.path(), body);
        put(d.path(), "Other.cs", target);
        put(d.path(), "Rival.cs", rival);
        let s = snap(d.path(), &mut Store::memory().unwrap());
        assert!(refs(&s, "Use.cs", "Box").is_empty(), "{body} + {rival} + {target}");
        assert!(refs(&s, "Use.cs", "Alias").is_empty(), "alias fallback");
    }
}
#[cfg(target_os = "linux")]
#[test]
fn qualified_authority_retracts_on_omitted_or_scope_change_and_matches_fresh() {
    let d = tempdir().unwrap();
    let p = d.path();
    qualified_fixture(p, ALIAS_USE);
    let mut db = Store::memory().unwrap();
    let base = snap(p, &mut db);
    exact_qualified(&base, "Use.cs", "Other.cs", 1, 63);
    assert!(
        !index(&mut db, p, "med", &Default::default())
            .unwrap()
            .published
    );
    // The omitted body is not needed to decide that source completeness is unknown.
    put(p, ".gitignore", "Hidden.cs\n");
    fs::write(p.join("Hidden.cs"), [0xff, 0xfe, 0xff]).unwrap();
    let omitted = snap(p, &mut db);
    assert_ne!(base.revision, omitted.revision);
    assert!(refs(&omitted, "Use.cs", "Box").is_empty());
    assert!(!omitted.files.iter().any(|f| f.path == "Hidden.cs"));
    assert!(
        !index(&mut db, p, "med", &Default::default())
            .unwrap()
            .published
    );
    let copy = tempdir().unwrap();
    qualified_fixture(copy.path(), ALIAS_USE);
    put(copy.path(), ".gitignore", "Hidden.cs\n");
    fs::write(copy.path().join("Hidden.cs"), [0xff, 0xfe, 0xff]).unwrap();
    let fresh = snap(copy.path(), &mut Store::memory().unwrap());
    assert_eq!(omitted, fresh);
    fs::remove_file(p.join("Hidden.cs")).unwrap();
    // A source selected but unreadable as UTF-8 also invalidates the census.
    fs::write(p.join("Binary.cs"), [0xff, 0x00, 0xff]).unwrap();
    assert!(refs(&snap(p, &mut db), "Use.cs", "Box").is_empty());
    fs::remove_file(p.join("Binary.cs")).unwrap();
    let restored = snap(p, &mut db);
    assert_eq!(base, restored);
    put(p, "Next.cs", "namespace Next; public class Box {}");
    put(
        p,
        "Use.cs",
        "using Alias=Next.Box; namespace N; public class Host { public Alias M()=>default; }",
    );
    let retarget = snap(p, &mut db);
    exact_qualified(&retarget, "Use.cs", "Next.cs", 1, 62);
    assert_eq!(retarget, snap(p, &mut Store::memory().unwrap()));
    // Existing copied snapshot remains exact; actual pinned SQLite reader is a public QA control.
    exact_qualified(&base, "Use.cs", "Other.cs", 1, 63);
    put(p, "A.csproj", "<Project/>");
    put(p, "B.csproj", "<Project/>");
    assert!(refs(&snap(p, &mut db), "Use.cs", "Box").is_empty());
    fs::remove_file(p.join("B.csproj")).unwrap();
    exact_qualified(&snap(p, &mut db), "Use.cs", "Next.cs", 1, 62);
}

#[cfg(target_os = "linux")]
#[test]
fn qualified_project_scope_and_compiler_authority_are_independent() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Artifact {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let d = tempdir().unwrap();
    let p = d.path().join("repo");
    put(&p, "A.csproj", "<Project/>");
    put(&p, "Use.cs", QUALIFIED_USE);
    put(&p, "Defs.cs", QUALIFIED_DEFS);
    put(&p, "Lib/Other.cs", QUALIFIED_TARGET);
    let mut db = Store::memory().unwrap();
    let base = snap(&p, &mut db);
    exact_qualified(&base, "Use.cs", "Lib/Other.cs", 1, 46);
    put(&p, "Lib/Inner.csproj", "<Project/>");
    assert!(refs(&snap(&p, &mut db), "Use.cs", "Box").is_empty());
    fs::remove_file(p.join("Lib/Inner.csproj")).unwrap();
    put(&p, "Lib/Global.cs", "global using Different=Other.Box;");
    assert!(refs(&snap(&p, &mut db), "Use.cs", "Box").is_empty());
    fs::remove_file(p.join("Lib/Global.cs")).unwrap();
    put(&p, ".gitignore", "hidden/\n");
    put(
        &p,
        "hidden/Rival.cs",
        "namespace N.Other; public class Box {}",
    );
    let hidden = snap(&p, &mut db);
    assert!(refs(&hidden, "Use.cs", "Box").is_empty());
    assert!(!hidden.files.iter().any(|f| f.path == "hidden/Rival.cs"));
    fs::remove_dir_all(p.join("hidden")).unwrap();
    assert_eq!(snap(&p, &mut db), base);
    for subject in ["Use.cs", "Lib/Other.cs"] {
        let blob = d.path().join("authority.scip");
        fs::write(
            &blob,
            Artifact {
                docs: vec![Doc {
                    path: subject.into(),
                    text: fs::read_to_string(p.join(subject)).unwrap(),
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
        let covered = db.snapshot("med").unwrap().unwrap();
        assert!(refs(&covered, "Use.cs", "Box").is_empty());
        assert!(index(&mut db, &p, "med", &Default::default()).is_err());
        assert_eq!(db.snapshot("med").unwrap().unwrap(), covered);
        index(
            &mut db,
            &p,
            "med",
            &IndexOptions {
                no_scip_guard: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(db.snapshot("med").unwrap().unwrap(), base);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn omitted_or_aliased_csharp_path_cannot_certify_qualified_navigation() {
    use std::os::unix::fs::symlink;
    let d = tempdir().unwrap();
    let p = d.path().join("repo");
    qualified_fixture(&p, QUALIFIED_USE);
    let mut db = Store::memory().unwrap();
    let base = snap(&p, &mut db);
    exact_qualified(&base, "Use.cs", "Other.cs", 1, 46);
    let hidden = d.path().join("external.cs");
    fs::write(&hidden, b"namespace N.Other; public class Box {}").unwrap();
    symlink(&hidden, p.join("Opaque.cs")).unwrap();
    let s = snap(&p, &mut db);
    assert!(refs(&s, "Use.cs", "Box").is_empty());
    assert!(!s.files.iter().any(|f| f.path == "Opaque.cs"));
    fs::remove_file(p.join("Opaque.cs")).unwrap();
    assert_eq!(snap(&p, &mut db), base);
    let link = d.path().join("same-inode.cs");
    fs::hard_link(p.join("Other.cs"), &link).unwrap();
    assert!(refs(&snap(&p, &mut db), "Use.cs", "Box").is_empty());
    fs::remove_file(link).unwrap();
    assert_eq!(snap(&p, &mut db), base);
}

#[cfg(not(target_os = "linux"))]
#[test]
fn qualified_type_proof_abstains_without_supported_held_metadata() {
    for body in [QUALIFIED_USE, ALIAS_USE] {
        let d = tempdir().unwrap();
        qualified_fixture(d.path(), body);
        let s = snap(d.path(), &mut Store::memory().unwrap());
        assert!(refs(&s, "Use.cs", "Box").is_empty());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn qualified_certificate_refuses_ignored_name_and_source_replacement_during_noop() {
    use cg_indexer::index_with_provenance;
    let d = tempdir().unwrap();
    let p = d.path();
    qualified_fixture(p, ALIAS_USE);
    put(p, ".gitignore", "Hidden.cs\n");
    let mut db = Store::memory().unwrap();
    let base = snap(p, &mut db);
    exact_qualified(&base, "Use.cs", "Other.cs", 1, 63);

    // Prior graph and raw inputs unchanged at scan time: this would be a
    // no-op. The observed publication boundary introduces an ignored rival.
    let err = index_with_provenance(&mut db, p, None, "med", &Default::default(), || {
        put(p, "Hidden.cs", "namespace N; public class Alias {}");
        Ok(serde_json::json!({"origin":"worktree","immutable":false}))
    })
    .unwrap_err();
    assert!(err.to_string().contains("C# qualified"), "{err}");
    assert_eq!(db.snapshot("med").unwrap().unwrap(), base);
    let omitted = snap(p, &mut db);
    assert!(refs(&omitted, "Use.cs", "Box").is_empty());
    assert!(!omitted.files.iter().any(|f| f.path == "Hidden.cs"));
    assert_eq!(omitted, snap(p, &mut Store::memory().unwrap()));
    fs::remove_file(p.join("Hidden.cs")).unwrap();
    assert_eq!(snap(p, &mut db), base);

    // Change the already-read declaration in place. Directory names and
    // marker names remain identical, but the held source stamp must differ.
    let err = index_with_provenance(&mut db, p, None, "med", &Default::default(), || {
        put(p, "Other.cs", "namespace Other; public class Fox {}");
        Ok(serde_json::json!({"origin":"worktree","immutable":false}))
    })
    .unwrap_err();
    assert!(
        err.to_string().contains("C# qualified source authority"),
        "{err}"
    );
    assert_eq!(db.snapshot("med").unwrap().unwrap(), base);
    assert!(refs(&snap(p, &mut db), "Use.cs", "Box").is_empty());
    put(p, "Other.cs", QUALIFIED_TARGET);
    assert_eq!(snap(p, &mut db), base);

    // Existing root-level project-rank policy protection runs before the C#
    // certificate recheck. Keep this refusal as a separate regression control.
    let err = index_with_provenance(&mut db, p, None, "med", &Default::default(), || {
        put(p, ".gitignore", "Other.cs\n");
        Ok(serde_json::json!({"origin":"worktree","immutable":false}))
    })
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        "fixed project rank inputs changed before publication; retry"
    );
    assert_eq!(db.snapshot("med").unwrap().unwrap(), base);
    assert!(refs(&snap(p, &mut db), "Use.cs", "Box").is_empty());
    put(p, ".gitignore", "Hidden.cs\n");
    assert_eq!(snap(p, &mut db), base);

    // Isolate the new C# fence: root rank inputs remain unchanged, but this
    // nested admitted scope's local ignore file changes in place. A mere
    // root-policy fence would allow the stale qualified reference to survive.
    let d = tempdir().unwrap();
    let p = d.path();
    let nested = p.join("Nested");
    qualified_fixture(&nested, ALIAS_USE);
    put(&nested, ".gitignore", "Hidden.cs\n");
    let mut db = Store::memory().unwrap();
    let base = snap(p, &mut db);
    exact_qualified(&base, "Nested/Use.cs", "Nested/Other.cs", 1, 63);
    let err = index_with_provenance(&mut db, p, None, "med", &Default::default(), || {
        put(&nested, ".gitignore", "Other.cs\n");
        Ok(serde_json::json!({"origin":"worktree","immutable":false}))
    })
    .unwrap_err();
    assert!(
        err.to_string().contains("C# qualified directory authority"),
        "{err}"
    );
    assert_eq!(db.snapshot("med").unwrap().unwrap(), base);
    let omitted = snap(p, &mut db);
    assert!(refs(&omitted, "Nested/Use.cs", "Box").is_empty());
    assert!(!omitted.files.iter().any(|f| f.path == "Nested/Other.cs"));
    assert_eq!(omitted, snap(p, &mut Store::memory().unwrap()));
    put(&nested, ".gitignore", "Hidden.cs\n");
    assert_eq!(snap(p, &mut db), base);
}

#[cfg(target_os = "linux")]
#[test]
fn qualified_certificate_refuses_nested_git_pointer_change_after_classification() {
    use cg_indexer::index_with_provenance;
    let d = tempdir().unwrap();
    let p = d.path();
    put(p, "A.csproj", "<Project/>");
    put(p, "Use.cs", QUALIFIED_USE);
    put(p, "Defs.cs", QUALIFIED_DEFS);
    put(p, "Lib/Other.cs", QUALIFIED_TARGET);
    // The existing scanner classifies a malformed regular marker as plain.
    put(p, "Lib/.git", "not a gitdir pointer\n");
    let mut db = Store::memory().unwrap();
    let base = snap(p, &mut db);
    exact_qualified(&base, "Use.cs", "Lib/Other.cs", 1, 46);
    let err = index_with_provenance(&mut db, p, None, "med", &Default::default(), || {
        // In-place pointer change; no parent directory-name mutation.
        put(
            p,
            "Lib/.git",
            "gitdir: /nonexistent/.git/worktrees/fixture\n",
        );
        Ok(serde_json::json!({"origin":"worktree","immutable":false}))
    })
    .unwrap_err();
    assert!(
        err.to_string().contains("nested repository marker"),
        "{err}"
    );
    assert_eq!(db.snapshot("med").unwrap().unwrap(), base);
    let current = snap(p, &mut db);
    assert!(refs(&current, "Use.cs", "Box").is_empty());
    assert!(!current.files.iter().any(|f| f.path == "Lib/Other.cs"));
    assert_eq!(current, snap(p, &mut Store::memory().unwrap()));
    put(p, "Lib/.git", "not a gitdir pointer\n");
    assert_eq!(snap(p, &mut db), base);
}
