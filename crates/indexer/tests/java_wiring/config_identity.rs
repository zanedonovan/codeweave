use super::*;
use cg_core::{CatalogEdgeScope, LocalIndexRequest, Node};
use serde_json::json;
use sha2::{Digest, Sha256};

const WORKER: &str = "src/main/java/com/example/Worker.java";
const PROPERTIES: &str = "src/main/java/com/example/CacheProperties.java";
const OTHER: &str = "src/main/java/com/example/Other.java";
const YAML: &str = "src/main/resources/application.yml";
const OLD_DERIVATION: &str = "cg-native-0be8aa4-20261222.117";

fn fixture() -> BTreeMap<String, String> {
    serde_json::from_str(include_str!("../fixtures/java_wiring/config_identity.json")).unwrap()
}

fn write_fixture(root: &Path) {
    for (path, source) in fixture() {
        put(root, &path, &source);
    }
}

fn generated(s: &Snapshot) -> Vec<&Node> {
    s.files
        .iter()
        .flat_map(|f| &f.nodes)
        .filter(|n| n.metadata["framework"] == "spring" && n.kind == "constant")
        .collect()
}

fn old_id(n: &Node) -> String {
    let tag = n.metadata["annotation"].as_str().unwrap();
    cg_kernel::node_id(
        &n.file_path,
        "constant",
        &format!("spring:{tag}:{}:{}", n.start_column, n.name),
        n.start_line,
    )
}

fn expected_id(n: &Node) -> String {
    let namespace = match n.metadata["annotation"].as_str().unwrap() {
        "Value" => "spring-value",
        "ConfigurationProperties" => "spring-cp",
        other => panic!("unexpected generated annotation {other}"),
    };
    format!(
        "{namespace}:{}",
        old_id(n).strip_prefix("constant:").unwrap()
    )
}

fn catalog_edges(view: &cg_core::ReadView<'_>, repo: &str, ids: Vec<String>) -> serde_json::Value {
    serde_json::to_value(
        view.inspect_index(
            repo,
            &LocalIndexRequest::Edges {
                ids,
                scope: CatalogEdgeScope::Outgoing,
                kinds: vec!["references".into()],
            },
        )
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn persisted_spring_namespaces_preserve_digest_sites_kind_and_reference_endpoints() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("repo");
    write_fixture(&root);
    let mut store = Store::open(d.path().join("graph.sqlite")).unwrap();
    let s = run(&mut store, &root);
    let nodes = generated(&s);
    assert_eq!(nodes.len(), 5);
    let mut sites = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for n in &nodes {
        let tag = n.metadata["annotation"].as_str().unwrap();
        assert_eq!(n.id, expected_id(n));
        let (_, digest) = n.id.split_once(':').unwrap();
        assert_eq!(digest.len(), 32);
        assert!(digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
        assert_eq!(
            n.metadata,
            json!({"framework":"spring","annotation":tag,"runtimeVerified":false})
        );
        assert_eq!(
            n.qualified_name,
            format!("{}::@{tag}:{}", n.file_path, n.name)
        );
        assert_eq!(n.language, "java");
        assert_eq!(n.start_line, n.end_line);
        assert_eq!(n.start_column + 1, n.end_column);
        assert!(n.scip_symbol.is_none() && n.signature.is_none());
        assert!(ids.insert(n.id.clone()));
        sites.insert((
            n.file_path.as_str(),
            n.name.as_str(),
            tag,
            n.start_line,
            n.start_column,
        ));
    }
    assert_eq!(
        sites,
        BTreeSet::from([
            (WORKER, "service.process", "Value", 6, 2),
            (WORKER, "service.process", "Value", 6, 50),
            (WORKER, "app.cache", "Value", 7, 2),
            (OTHER, "service.process", "Value", 4, 2),
            (PROPERTIES, "app.cache", "ConfigurationProperties", 3, 0),
        ])
    );
    // Stored normalized endpoints and serialized per-file evidence agree,
    // with an exact relation at each repeated annotation, not a merged edge.
    let read = store.read_view().unwrap();
    let normalized = read.local_graph("fixture").unwrap();
    let batch = read
        .nodes_by_ids("fixture", &ids.iter().cloned().collect::<Vec<_>>())
        .unwrap();
    assert_eq!(batch.keys().cloned().collect::<BTreeSet<_>>(), ids);
    for n in nodes {
        assert_eq!(batch[&n.id].kind, "constant");
        assert_eq!(
            normalized.node(&n.id).unwrap().qualified_name,
            n.qualified_name
        );
        let edges: Vec<_> = s
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.source == n.id)
            .collect();
        let wanted = if n.name == "service.process" {
            Some("process")
        } else if n.file_path == PROPERTIES {
            Some("enabled")
        } else {
            None
        }; // A parent key need not have an admitted leaf edge.
        if let Some(target_name) = wanted {
            let [edge] = edges.as_slice() else {
                panic!("expected exactly one reference for {}", n.id)
            };
            assert_eq!(edge.kind, "references");
            assert_eq!(edge.provenance, "heuristic");
            assert_eq!(edge.line, Some(n.start_line));
            assert_eq!(edge.column, Some(n.start_column));
            assert_eq!(
                edge.metadata,
                json!({"basis":"spring:property-declaration","runtimeVerified":false})
            );
            let target = normalized.node(&edge.target).unwrap();
            assert_eq!(
                (target.file_path.as_str(), target.name.as_str()),
                (YAML, target_name)
            );
            assert!(normalized.outgoing(&n.id).any(|e| e.target == edge.target
                && e.kind == "references"
                && e.line == edge.line
                && e.column == edge.column));
            let exact = catalog_edges(&read, "fixture", vec![n.id.clone()]);
            assert_eq!(exact["edges"].as_array().unwrap().len(), 1);
            assert_eq!(exact["edges"][0]["source"], n.id);
            assert_eq!(exact["edges"][0]["target"], edge.target);
        }
        let query = read
            .query(Some("fixture"), "node", &json!({"symbol":n.id}))
            .unwrap();
        assert_eq!(query["nodes"].as_array().unwrap().len(), 1);
        assert_eq!(query["nodes"][0]["id"], n.id);
        let old = read
            .query(Some("fixture"), "node", &json!({"symbol":old_id(n)}))
            .unwrap();
        assert!(old["nodes"].as_array().unwrap().is_empty());
    }
    assert!(!pairs(&s)
        .iter()
        .any(|(src, kind, dst)| src.ends_with("Worker.java:run")
            && kind == "calls"
            && dst.starts_with(YAML)));
    drop(read);
    let raw = store.raw_cache("fixture").unwrap();
    assert!(raw
        .iter()
        .flat_map(|(_, f)| &f.nodes)
        .all(|n| !n.id.starts_with("spring-value:") && !n.id.starts_with("spring-cp:")));
    let ordinary = s
        .files
        .iter()
        .find(|f| f.path == "ordinary.ts")
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.name == "process")
        .unwrap();
    assert_eq!(ordinary.kind, "constant");
    assert_eq!(
        ordinary.id,
        cg_kernel::node_id(
            "ordinary.ts",
            &ordinary.kind,
            "process",
            ordinary.start_line
        )
    );
    assert!(raw
        .iter()
        .flat_map(|(_, f)| &f.nodes)
        .any(|n| n.id == ordinary.id));
}

fn legacy_cache_key(f: &cg_core::GraphFile) -> String {
    let mut h = Sha256::new();
    for v in [OLD_DERIVATION, &f.path, &f.language, &f.content_hash] {
        h.update((v.len() as u64).to_le_bytes());
        h.update(v.as_bytes());
    }
    format!("{:x}", h.finalize())
}

#[test]
fn legacy_prefix_archive_republishes_atomically_without_alias_or_cross_repo_fallback() {
    // Seeded legacy-prefix archive is an SDK migration control, not an actual
    // old executable result. Old/new CLI comparison is a separate acceptance check.
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("repo");
    write_fixture(&root);
    let mut fresh = Store::memory().unwrap();
    let expected = run(&mut fresh, &root);
    let raw = fresh.raw_cache("fixture").unwrap();
    let replacements: BTreeMap<_, _> = generated(&expected)
        .into_iter()
        .map(|n| (n.id.clone(), old_id(n)))
        .collect();
    assert_eq!(replacements.len(), 5);
    let new_ids: Vec<_> = replacements.keys().cloned().collect();
    let old_ids: Vec<_> = replacements.values().cloned().collect();
    let mut legacy = expected.clone();
    legacy.revision = "legacy-prefix-fixture".into();
    for f in &mut legacy.files {
        for n in &mut f.nodes {
            if let Some(old) = replacements.get(&n.id) {
                n.id = old.clone();
            }
        }
        for e in &mut f.edges {
            if let Some(old) = replacements.get(&e.source) {
                e.source = old.clone();
            }
            if let Some(old) = replacements.get(&e.target) {
                e.target = old.clone();
            }
        }
    }
    let old_cache: Vec<_> = raw
        .iter()
        .map(|(_, f)| (legacy_cache_key(f), f.clone()))
        .collect();
    let path = d.path().join("graph.sqlite");
    let mut writer = Store::open(&path).unwrap();
    writer
        .replace_with_cache(&legacy, None, &old_cache)
        .unwrap();
    let mut sibling = legacy.clone();
    sibling.repo = "other".into();
    writer.replace(&sibling).unwrap();
    let reader = Store::open_read_only(&path).unwrap();
    let pinned = reader.read_view().unwrap();
    let before = catalog_edges(&pinned, "fixture", old_ids.clone());
    assert_eq!(
        pinned.snapshot_revision("fixture").unwrap(),
        legacy.revision
    );
    assert_eq!(pinned.nodes_by_ids("fixture", &old_ids).unwrap().len(), 5);
    assert!(pinned.nodes_by_ids("fixture", &new_ids).unwrap().is_empty());

    let report = cg_indexer::index(&mut writer, &root, "fixture", &Default::default()).unwrap();
    assert!(report.published);
    assert_eq!(report.revision, expected.revision);
    assert_eq!(report.reused, 0);
    assert_eq!(report.extracted, raw.len());
    assert_eq!(writer.snapshot("fixture").unwrap().unwrap(), expected);
    assert_eq!(writer.raw_cache("fixture").unwrap(), raw);
    assert!(raw
        .iter()
        .all(|(key, _)| !old_cache.iter().any(|(old, _)| old == key)));
    assert_eq!(
        pinned.snapshot_revision("fixture").unwrap(),
        legacy.revision
    );
    assert_eq!(catalog_edges(&pinned, "fixture", old_ids.clone()), before);
    assert!(pinned.nodes_by_ids("fixture", &new_ids).unwrap().is_empty());
    drop(pinned);
    assert_eq!(writer.snapshot("other").unwrap().unwrap(), sibling);
    let current = writer.read_view().unwrap();
    assert!(current
        .nodes_by_ids("fixture", &old_ids)
        .unwrap()
        .is_empty());
    assert_eq!(current.nodes_by_ids("fixture", &new_ids).unwrap().len(), 5);
    assert_eq!(current.nodes_by_ids("other", &old_ids).unwrap().len(), 5);
    assert!(current.nodes_by_ids("other", &new_ids).unwrap().is_empty());
    for id in &old_ids {
        let result = current
            .query(Some("fixture"), "node", &json!({"symbol":id}))
            .unwrap();
        assert!(result["nodes"].as_array().unwrap().is_empty());
    }
    drop(current);
    let noop = cg_indexer::index(&mut writer, &root, "fixture", &Default::default()).unwrap();
    assert!(!noop.published);
    assert_eq!(noop.revision, expected.revision);
    assert_eq!(writer.snapshot("fixture").unwrap().unwrap(), expected);
}

#[test]
fn scip_coverage_preserves_existing_spring_annotation_authority() {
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
    struct Scip {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let contents = fixture();
    for path in [WORKER, YAML] {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("repo");
        write_fixture(&root);
        let scip = d.path().join("synthetic.scip");
        fs::write(
            &scip,
            Scip {
                docs: vec![Doc {
                    path: path.into(),
                    text: contents[path].clone(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut st = Store::memory().unwrap();
        cg_indexer::index(
            &mut st,
            &root,
            "fixture",
            &cg_indexer::IndexOptions {
                scip: vec![scip],
                ..Default::default()
            },
        )
        .unwrap();
        let s = st.snapshot("fixture").unwrap().unwrap();
        let generated = generated(&s);
        assert_eq!(generated.len(), if path == WORKER { 2 } else { 5 });
        assert!(generated.iter().all(|n| n.id == expected_id(n)));
        if path == WORKER {
            assert!(generated.iter().all(|n| n.file_path != WORKER));
        } else {
            assert!(s
                .files
                .iter()
                .flat_map(|f| &f.edges)
                .all(|e| e.metadata["basis"] != "spring:property-declaration"));
        }
    }
}

#[test]
fn bounded_digest_is_independent_of_long_admitted_key_and_path_without_expanding_authority() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let package = "module".repeat(30);
    let path = format!("src/main/java/{package}/LongValue.java");
    put(root, "pom.xml", &fixture()["pom.xml"]);
    let key = "a".repeat(1024);
    let valid = format!(
        "package {package};\nimport org.springframework.beans.factory.annotation.Value;\npublic class LongValue {{\n  @Value(\"${{{key}}}\") String value;\n}}\n"
    );
    put(root, &path, &valid);
    let mut store = Store::memory().unwrap();
    let snapshot = run(&mut store, root);
    let nodes = generated(&snapshot);
    let [node] = nodes.as_slice() else {
        panic!("expected an admitted bounded key")
    };
    assert_eq!(node.name, key);
    assert_eq!(node.id, expected_id(node));
    assert_eq!(node.id.len(), "spring-value:".len() + 32);
    for invalid in [
        valid.replace(
            "org.springframework.beans.factory.annotation.Value",
            "foreign.Value",
        ),
        valid.replace(&key, &"a".repeat(1025)),
        valid.replace(&format!("${{{key}}}"), "#{runtime.call()}"),
    ] {
        put(root, &path, &invalid);
        assert!(generated(&run(&mut store, root)).is_empty());
    }
    put(root, &path, &valid);
    assert_eq!(run(&mut store, root), snapshot);
}
