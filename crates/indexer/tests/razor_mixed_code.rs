//! Imported type navigation in a source-supported mixed Razor block, not a Razor compiler.
#![cfg(target_os = "linux")]
use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{IndexOptions, index};
use std::{collections::BTreeMap, path::Path};
const PAGE: &str = include_str!("fixtures/razor_mixed_code/Pages/List.razor");
const IMPORTS: &str = include_str!("fixtures/razor_mixed_code/Pages/_Imports.razor");
const PROJECT: &str = include_str!("fixtures/razor_mixed_code/App.csproj");
const FILES: &[(&str, &str)] = &[
    (
        "Services/CatalogService.cs",
        include_str!("fixtures/razor_mixed_code/Services/CatalogService.cs"),
    ),
    (
        "Models/CatalogBrand.cs",
        include_str!("fixtures/razor_mixed_code/Models/CatalogBrand.cs"),
    ),
    (
        "Decoys/OtherCatalogService.cs",
        include_str!("fixtures/razor_mixed_code/Decoys/OtherCatalogService.cs"),
    ),
    (
        "Decoys/OtherCatalogBrand.cs",
        include_str!("fixtures/razor_mixed_code/Decoys/OtherCatalogBrand.cs"),
    ),
    ("App.csproj", PROJECT),
    ("Pages/_Imports.razor", IMPORTS),
    ("Pages/List.razor", PAGE),
];
fn put(root: &Path, path: &str, body: &str) {
    let p = root.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}
fn prepare(root: &Path) {
    for (p, b) in FILES {
        put(root, p, b);
    }
}
fn graph(s: &Snapshot) -> &GraphFile {
    s.files
        .iter()
        .find(|f| f.path == "Pages/List.razor")
        .unwrap()
}
fn raw_page(st: &Store) -> GraphFile {
    st.raw_cache("r")
        .unwrap()
        .into_iter()
        .map(|(_, f)| f)
        .find(|f| f.path == "Pages/List.razor")
        .unwrap()
}
fn links(s: &Snapshot) -> Vec<(String, u32, u32, bool)> {
    let ids = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (n.id.as_str(), n))
        .collect::<BTreeMap<_, _>>();
    let mut got = Vec::new();
    for e in &graph(s).edges {
        if e.metadata["basis"] != "razor-imported-field-type" {
            continue;
        }
        assert_eq!(e.kind, "references");
        assert_eq!(e.provenance, "heuristic");
        assert_eq!(e.metadata["runtimeVerified"], false);
        assert_eq!(e.metadata["classpathVerified"], false);
        assert_eq!(ids[e.source.as_str()].kind, "component");
        let target = ids[e.target.as_str()];
        assert_eq!(target.kind, "class");
        got.push((
            target.qualified_name.clone(),
            e.line.unwrap(),
            e.column.unwrap(),
            e.metadata["sourceProfile"] == "mixed-code",
        ));
    }
    got.sort();
    got
}
fn expected(mixed: bool) -> Vec<(String, u32, u32, bool)> {
    vec![
        ("App.Models::CatalogBrand".into(), 4, 10, mixed),
        ("App.Services::CatalogService".into(), 3, 10, mixed),
    ]
}
fn run(root: &Path, st: &mut Store) -> (Snapshot, bool, u64) {
    let r = index(st, root, "r", &IndexOptions::default()).unwrap();
    (
        st.snapshot("r").unwrap().unwrap(),
        r.published,
        r.extracted as u64,
    )
}
fn verify(root: &Path, st: &mut Store, want: &[(String, u32, u32, bool)]) -> Snapshot {
    let (warm, _, _) = run(root, st);
    let (fresh, _, _) = run(root, &mut Store::memory().unwrap());
    assert_eq!(warm, fresh);
    assert_eq!(links(&warm), want);
    warm
}
#[test]
fn mixed_fields_exact_raw_and_plain_control() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    prepare(root);
    let mut st = Store::memory().unwrap();
    let first = verify(root, &mut st, &expected(true));
    let raw = raw_page(&st);
    let public = cg_extract::extract("Pages/List.razor", PAGE, "razor").unwrap();
    assert_eq!(raw.references, public.references);
    assert_eq!(raw.nodes, public.nodes);
    assert_eq!(raw.edges, public.edges);
    let mut refs = raw
        .references
        .iter()
        .map(|r| {
            (
                r.reference_name.as_str(),
                r.reference_kind.as_str(),
                r.line,
                r.column,
            )
        })
        .collect::<Vec<_>>();
    refs.sort();
    assert_eq!(
        refs,
        vec![
            ("CatalogBrand", "references", 4, 10),
            ("CatalogService", "references", 3, 10),
            ("_svc.Load", "calls", 5, 27)
        ]
    );
    assert!(
        !graph(&first)
            .edges
            .iter()
            .any(|e| e.kind == "calls" && e.line == Some(5))
    );
    put(
        root,
        "Pages/List.razor",
        &PAGE.replace("  private void Refresh() { _svc.Load(); }\n", ""),
    );
    verify(root, &mut st, &expected(false));
    put(
        root,
        "Pages/List.razor",
        &PAGE.replace(
            "{ _svc.Load(); }",
            "{ string marker = \"}\"; _svc.Load(); }",
        ),
    );
    verify(root, &mut st, &expected(true));
    put(root, "Pages/List.razor", PAGE);
    assert_eq!(verify(root, &mut st, &expected(true)), first);
    assert_eq!(raw_page(&st), raw);
    let (noop, published, extracted) = run(root, &mut st);
    assert_eq!(noop, first);
    assert!(!published);
    assert_eq!(extracted, 0);
}
#[test]
fn mixed_fields_source_authority_and_omissions() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    prepare(root);
    let mut st = Store::memory().unwrap();
    let original = verify(root, &mut st, &expected(true));
    put(
        root,
        "Pages/_Imports.razor",
        "@using App.Services\n@using App.Models\n@using Other.Models\n",
    );
    verify(root, &mut st, &[expected(true)[1].clone()]);
    put(root, "Pages/_Imports.razor", IMPORTS);
    put(
        root,
        "Decoys/RootShadow.cs",
        "namespace App { public class CatalogService {} }\n",
    );
    verify(root, &mut st, &[expected(true)[0].clone()]);
    std::fs::remove_file(root.join("Decoys/RootShadow.cs")).unwrap();
    put(
        root,
        "App.csproj",
        &PROJECT.replace(
            "<RootNamespace>App</RootNamespace>",
            "<RootNamespace>Other.Services</RootNamespace>",
        ),
    );
    verify(root, &mut st, &[expected(true)[0].clone()]);
    put(root, "App.csproj", PROJECT);
    put(root, "Directory.Build.props", "<Project/>\n");
    verify(root, &mut st, &[]);
    std::fs::remove_file(root.join("Directory.Build.props")).unwrap();
    put(root, "Other/CatalogBrand.razor", "<h1>Decoy</h1>\n");
    verify(root, &mut st, &[expected(true)[1].clone()]);
    std::fs::remove_file(root.join("Other/CatalogBrand.razor")).unwrap();
    put(root, ".gitignore", "Pages/Hidden.razor\n");
    let before = verify(root, &mut st, &expected(true));
    put(root, "Pages/Hidden.razor", "<h1>Hidden</h1>\n");
    let (retracted, published, extracted) = run(root, &mut st);
    assert!(published);
    assert_eq!(extracted, 0);
    assert_ne!(retracted.revision, before.revision);
    assert!(links(&retracted).is_empty());
    verify(root, &mut st, &[]);
    std::fs::remove_file(root.join("Pages/Hidden.razor")).unwrap();
    assert_eq!(verify(root, &mut st, &expected(true)), before);
    std::fs::remove_file(root.join(".gitignore")).unwrap();
    for edit in [
        PAGE.replace("private void Refresh()", "private void CatalogService()"),
        PAGE.replace(
            "  private void Refresh() { _svc.Load(); }",
            "  private class CatalogService {}\n  private void Refresh() {}",
        ),
        PAGE.replace(
            "  private void Refresh() { _svc.Load(); }",
            "  private void Refresh<T>() {}",
        ),
        PAGE.replace(
            "  private void Refresh() { _svc.Load(); }",
            "  private int Count { get; set; }\n  private void Refresh() {}",
        ),
        PAGE.replace(
            "  private void Refresh() { _svc.Load(); }",
            "#if DEBUG\n  private void Refresh() {}\n#endif",
        ),
    ] {
        put(root, "Pages/List.razor", &edit);
        verify(root, &mut st, &[]);
    }
    put(root, "Pages/List.razor", PAGE);
    std::fs::remove_file(root.join("App.csproj")).unwrap();
    verify(root, &mut st, &[]);
    put(root, "App.csproj", PROJECT);
    put(
        root,
        "Pages/_Imports.razor",
        "@namespace App.Pages\n@using App.Services\n@using App.Models\n",
    );
    verify(root, &mut st, &[]);
    put(root, "Pages/_Imports.razor", IMPORTS);
    assert_eq!(verify(root, &mut st, &expected(true)), original);
}
#[test]
fn mixed_fields_compiler_coverage_does_not_promote_covered_sites() {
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
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("project");
    prepare(&root);
    for (path, want) in [
        ("Pages/List.razor", vec![]),
        ("Pages/_Imports.razor", vec![]),
        (
            "Services/CatalogService.cs",
            vec![expected(true)[0].clone()],
        ),
    ] {
        let scip = d.path().join("doc.scip");
        std::fs::write(
            &scip,
            Idx {
                docs: vec![Doc {
                    path: path.into(),
                    text: std::fs::read_to_string(root.join(path)).unwrap(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut st = Store::memory().unwrap();
        index(
            &mut st,
            &root,
            "r",
            &IndexOptions {
                scip: vec![scip],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(links(&st.snapshot("r").unwrap().unwrap()), want);
    }
}

#[test]
fn mixed_fields_nested_project_and_global_budget_abstain_without_plain_regression() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    prepare(root);
    let mut st = Store::memory().unwrap();
    let first = verify(root, &mut st, &expected(true));
    // The parent SDK globs are not known to exclude a nested project.
    put(root, "Child/Nested.csproj", PROJECT);
    verify(root, &mut st, &[]);
    std::fs::remove_file(root.join("Child/Nested.csproj")).unwrap();
    assert_eq!(verify(root, &mut st, &expected(true)), first);
    for i in 0..129 {
        put(root, &format!("Other/Small{i}.razor"), "<h1>Small</h1>\n");
    }
    let (mixed, _, _) = run(root, &mut st);
    assert!(links(&mixed).is_empty());
    put(
        root,
        "Pages/List.razor",
        &PAGE.replace("  private void Refresh() { _svc.Load(); }\n", ""),
    );
    let (plain, _, _) = run(root, &mut st);
    assert_eq!(links(&plain), expected(false));
}
