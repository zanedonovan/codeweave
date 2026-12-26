use super::*;
use cg_core::{CatalogEdgeScope, LocalIndexRequest, Node, ReadView};
use serde::Deserialize;
use sha2::{Digest, Sha256};

const OLD_DERIVATION: &str = "cg-native-0be8aa4-20261222.118";
type GeneratedSite = (String, String, String, String, u32, u32);
type SyntaxSite = (String, String, u32, u32, String, String);
type OrdinarySite = (String, String, String);
type NaturalLink = (String, String, String, String, String, String);

#[derive(Deserialize)]
struct Lane {
    files: BTreeMap<String, String>,
    source_sha256: BTreeMap<String, String>,
    generated_expected: Vec<GeneratedSite>,
    syntax_expected: Vec<SyntaxSite>,
    ordinary_expected: Vec<OrdinarySite>,
    link_expected: Vec<NaturalLink>,
}

fn lanes() -> BTreeMap<String, Lane> {
    serde_json::from_str(include_str!(
        "../fixtures/native_mobile/identity_lanes.json"
    ))
    .unwrap()
}

fn tag(n: &Node) -> &str {
    n.metadata["synthesizedBy"].as_str().unwrap_or("")
}
fn generated(s: &Snapshot) -> Vec<&Node> {
    s.files
        .iter()
        .flat_map(|f| &f.nodes)
        .filter(|n| matches!(tag(n), "expo-module" | "rn-export" | "fabric-spec"))
        .collect()
}
fn qualifier(n: &Node) -> &str {
    n.qualified_name
        .strip_prefix(&format!("{}::", n.file_path))
        .unwrap()
}
// Independent ordered length-framing oracle; the test does not call the
// production constructor for the expected identity.
fn digest(namespace: &str, parts: &[&str]) -> String {
    let mut h = Sha256::new();
    h.update(b"codeweave/framework-node/v1\0");
    for p in std::iter::once(namespace).chain(parts.iter().copied()) {
        h.update((p.len() as u64).to_be_bytes());
        h.update(p.as_bytes());
    }
    let hex = format!("{:x}", h.finalize());
    format!("{namespace}:{}", &hex[..32])
}
fn expected_id(n: &Node) -> String {
    let namespace = match tag(n) {
        "expo-module" => "expo-module",
        "rn-export" => "rn-export",
        "fabric-spec" => "fabric-component",
        other => panic!("unexpected generated tag {other}"),
    };
    digest(
        namespace,
        &[
            &n.kind,
            &n.file_path,
            tag(n),
            qualifier(n),
            &n.name,
            &n.start_line.to_string(),
            &n.start_column.to_string(),
        ],
    )
}
fn old_id(n: &Node, tag: &str) -> String {
    let line = n.start_line.to_string();
    let column = n.start_column.to_string();
    let parts = [
        n.file_path.as_str(),
        tag,
        qualifier(n),
        n.name.as_str(),
        &line,
        &column,
    ];
    if 12 + parts.iter().map(|p| p.len()).sum::<usize>() <= 384 {
        format!("mobile:{}", parts.join(":"))
    } else {
        digest(
            "mobile",
            &[
                &n.kind,
                &n.file_path,
                tag,
                qualifier(n),
                &n.name,
                &line,
                &column,
            ],
        )
    }
}
fn write_lane(root: &Path, lane: &Lane) {
    for (path, source) in &lane.files {
        assert_eq!(
            format!("{:x}", Sha256::digest(source.as_bytes())),
            lane.source_sha256[path]
        );
        put(root, path, source);
    }
    assert_eq!(lane.files.len(), lane.source_sha256.len());
}
fn catalog(view: &ReadView<'_>, repo: &str, ids: Vec<String>) -> serde_json::Value {
    serde_json::to_value(
        view.inspect_index(
            repo,
            &LocalIndexRequest::Edges {
                ids,
                scope: CatalogEdgeScope::Both,
                kinds: vec![],
            },
        )
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn exact_mobile_generated_namespaces_roundtrip_with_existing_links_and_syntax_only_authority() {
    for (label, lane) in lanes() {
        let d = tempdir().unwrap();
        let p = d.path().join("repo");
        write_lane(&p, &lane);
        let mut st = Store::open(d.path().join("graph.sqlite")).unwrap();
        let s = snapshot(&p, &mut st);
        let nodes = generated(&s);
        let actual: BTreeSet<GeneratedSite> = nodes
            .iter()
            .map(|n| {
                (
                    tag(n).into(),
                    n.file_path.clone(),
                    n.name.clone(),
                    n.kind.clone(),
                    n.start_line,
                    n.start_column,
                )
            })
            .collect();
        assert_eq!(nodes.len(), lane.generated_expected.len(), "{label}");
        assert_eq!(
            actual,
            lane.generated_expected
                .iter()
                .cloned()
                .collect::<BTreeSet<_>>(),
            "{label}"
        );
        assert_names_at_source_spans(&s, &p);
        let all: BTreeMap<_, _> = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, n))
            .collect();
        let edges: Vec<_> = s.files.iter().flat_map(|f| &f.edges).collect();
        let relations: BTreeSet<NaturalLink> = edges
            .iter()
            .filter_map(|e| {
                let tag = e.metadata["synthesizedBy"].as_str()?;
                if !matches!(
                    tag,
                    "jsx-render"
                        | "fabric-component-provider"
                        | "mobile-native-call"
                        | "mobile-platform-alternative"
                ) {
                    return None;
                }
                let (src, dst) = (all[&e.source], all[&e.target]);
                Some((
                    src.file_path.clone(),
                    src.name.clone(),
                    e.kind.clone(),
                    dst.file_path.clone(),
                    dst.name.clone(),
                    tag.into(),
                ))
            })
            .collect();
        assert_eq!(
            edges
                .iter()
                .filter(|e| matches!(
                    e.metadata["synthesizedBy"].as_str(),
                    Some(
                        "jsx-render"
                            | "fabric-component-provider"
                            | "mobile-native-call"
                            | "mobile-platform-alternative"
                    )
                ))
                .count(),
            lane.link_expected.len(),
            "{label}"
        );
        assert_eq!(
            relations,
            lane.link_expected.iter().cloned().collect::<BTreeSet<_>>(),
            "{label}"
        );
        let syntax: Vec<_> = all
            .values()
            .filter(|n| n.kind == "native_registration_site")
            .collect();
        assert_eq!(syntax.len(), lane.syntax_expected.len(), "{label}");
        for (file, name, line, col, syntax_name, reason) in &lane.syntax_expected {
            let n = syntax
                .iter()
                .find(|n| n.file_path == *file && n.name == *name)
                .unwrap();
            let platform = if file.ends_with(".kt") {
                "kotlin"
            } else {
                "objc"
            };
            assert_eq!(n.id, format!("mobile-site:{file}:{platform}:{line}:{col}"));
            assert_eq!((n.start_line, n.start_column), (*line, *col));
            assert_eq!(
                n.metadata,
                json!({"synthesizedBy":"native-registration-syntax","syntax":syntax_name,
                "registrationVerified":false,"isExported":false,"callable":false,"sourceEvidenceGap":reason})
            );
            let incident: Vec<_> = edges
                .iter()
                .filter(|e| e.source == n.id || e.target == n.id)
                .collect();
            assert_eq!(incident.len(), 1);
            assert_eq!(incident[0].kind, "contains");
            assert_eq!(incident[0].target, n.id);
        }
        let raw = st.raw_cache("mobile").unwrap();
        assert!(raw
            .iter()
            .flat_map(|(_, f)| &f.nodes)
            .all(|n| !matches!(tag(n), "expo-module" | "rn-export" | "fabric-spec")));
        for (file, name, kind) in &lane.ordinary_expected {
            let ordinary: Vec<_> = all
                .values()
                .filter(|n| n.file_path == *file && n.name == *name && n.kind == *kind)
                .collect();
            assert_eq!(ordinary.len(), 1);
            let n = ordinary[0];
            assert!(raw.iter().flat_map(|(_, f)| &f.nodes).any(|r| r.id == n.id));
            assert!(n.id.starts_with(&format!("{kind}:")));
        }
        let read = st.read_view().unwrap();
        let graph = read.local_graph("mobile").unwrap();
        let ids: Vec<_> = nodes.iter().map(|n| n.id.clone()).collect();
        let batch = read.nodes_by_ids("mobile", &ids).unwrap();
        assert_eq!(batch.len(), nodes.len());
        for n in nodes {
            assert_eq!(n.id, expected_id(n), "{label}");
            assert_eq!(n.id.split_once(':').unwrap().1.len(), 32);
            assert_eq!(n.metadata["isExported"], true);
            assert_eq!(batch[&n.id].kind, n.kind);
            assert_eq!(graph.node(&n.id).unwrap().qualified_name, n.qualified_name);
            let projected = catalog(&read, "mobile", vec![n.id.clone()]);
            assert_eq!(
                projected["edges"].as_array().unwrap().len(),
                edges
                    .iter()
                    .filter(|e| e.source == n.id || e.target == n.id)
                    .count()
            );
            let exact = read
                .query(Some("mobile"), "node", &json!({"symbol":n.id}))
                .unwrap();
            assert_eq!(exact["nodes"].as_array().unwrap().len(), 1);
            assert_eq!(exact["nodes"][0]["id"], n.id);
            let stale = read
                .query(Some("mobile"), "node", &json!({"symbol":old_id(n,tag(n))}))
                .unwrap();
            assert!(stale["nodes"].as_array().unwrap().is_empty());
        }
    }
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
fn legacy_mobile_archives_republish_exact_ids_atomically_preserving_pinned_and_other_repositories()
{
    // Seeded old-prefix archive is a Rust SDK test control. The real old
    // executable comparison is separately witnessed with held old archives.
    for (label, lane) in lanes() {
        if lane.generated_expected.is_empty() {
            continue;
        }
        let d = tempdir().unwrap();
        let p = d.path().join("repo");
        write_lane(&p, &lane);
        let mut fresh = Store::memory().unwrap();
        let expected = snapshot(&p, &mut fresh);
        let raw = fresh.raw_cache("mobile").unwrap();
        let remap: BTreeMap<_, _> = generated(&expected)
            .iter()
            .map(|n| (n.id.clone(), old_id(n, tag(n))))
            .collect();
        assert_eq!(remap.len(), lane.generated_expected.len(), "{label}");
        let new_ids: Vec<_> = remap.keys().cloned().collect();
        let old_ids: Vec<_> = remap.values().cloned().collect();
        let mut legacy = expected.clone();
        legacy.revision = "legacy-mobile-fixture".into();
        for f in &mut legacy.files {
            for n in &mut f.nodes {
                if let Some(old) = remap.get(&n.id) {
                    n.id = old.clone();
                }
            }
            for e in &mut f.edges {
                if let Some(old) = remap.get(&e.source) {
                    e.source = old.clone();
                }
                if let Some(old) = remap.get(&e.target) {
                    e.target = old.clone();
                }
            }
            assert!(f
                .references
                .iter()
                .all(|r| !remap.contains_key(&r.from_node_id)));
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
        let held = reader.read_view().unwrap();
        let before = catalog(&held, "mobile", old_ids.clone());
        assert_eq!(held.snapshot_revision("mobile").unwrap(), legacy.revision);
        assert_eq!(
            held.nodes_by_ids("mobile", &old_ids).unwrap().len(),
            old_ids.len()
        );
        assert!(held.nodes_by_ids("mobile", &new_ids).unwrap().is_empty());
        let report = index(&mut writer, &p, "mobile", &Default::default()).unwrap();
        assert!(report.published);
        assert_eq!(report.revision, expected.revision);
        assert_eq!(report.reused, 0);
        assert_eq!(report.extracted, raw.len());
        assert_eq!(writer.snapshot("mobile").unwrap().unwrap(), expected);
        assert_eq!(writer.raw_cache("mobile").unwrap(), raw);
        assert!(raw
            .iter()
            .all(|(key, _)| !old_cache.iter().any(|(old, _)| old == key)));
        assert_eq!(held.snapshot_revision("mobile").unwrap(), legacy.revision);
        assert_eq!(catalog(&held, "mobile", old_ids.clone()), before);
        assert_eq!(
            held.nodes_by_ids("mobile", &old_ids).unwrap().len(),
            old_ids.len()
        );
        assert!(held.nodes_by_ids("mobile", &new_ids).unwrap().is_empty());
        drop(held);
        assert_eq!(writer.snapshot("other").unwrap().unwrap(), sibling);
        let current = writer.read_view().unwrap();
        assert!(current.nodes_by_ids("mobile", &old_ids).unwrap().is_empty());
        assert_eq!(
            current.nodes_by_ids("mobile", &new_ids).unwrap().len(),
            new_ids.len()
        );
        assert_eq!(
            current.nodes_by_ids("other", &old_ids).unwrap().len(),
            old_ids.len()
        );
        assert!(current.nodes_by_ids("other", &new_ids).unwrap().is_empty());
        for n in generated(&expected) {
            let q = current
                .query(Some("mobile"), "node", &json!({"symbol":old_id(n,tag(n))}))
                .unwrap();
            assert!(q["nodes"].as_array().unwrap().is_empty());
            let hits = current
                .query(
                    Some("mobile"),
                    "search",
                    &json!({"query":n.name,"kind":n.kind,"limit":128}),
                )
                .unwrap();
            assert!(hits["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|hit| hit["id"] == n.id));
            assert!(hits["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .all(|hit| hit["id"] != old_id(n, tag(n))));
        }
        drop(current);
        let noop = index(&mut writer, &p, "mobile", &Default::default()).unwrap();
        assert!(!noop.published);
        assert_eq!(noop.revision, expected.revision);
        assert_eq!(writer.snapshot("mobile").unwrap().unwrap(), expected);
    }
}

#[test]
fn standalone_syntax_ids_and_fragment_metadata_stay_historical_and_graph_digest_tracks_utf16() {
    use cg_indexer::route_candidates::{bounded_framework_id, inspect};
    let all = lanes();
    for (lane, path, framework) in [
        ("fabric", "spec/MyViewNativeComponent.ts", "fabric"),
        ("expo-platforms", "ios/BatteryModule.swift", "expo"),
        ("expo-platforms", "android/BatteryModule.kt", "expo"),
    ] {
        let out = inspect(framework, path, &all[lane].files[path]).unwrap();
        assert_eq!(out.nodes.len(), if framework == "fabric" { 2 } else { 1 });
        assert!(out.references.is_empty());
        for n in out.nodes {
            let tag = if framework == "expo" {
                "expo-declaration-syntax"
            } else if n.kind == "component" {
                "fabric-spec"
            } else {
                "fabric-property-syntax"
            };
            assert_eq!(n.id, old_id(&n, tag));
            assert_eq!(
                n.metadata,
                json!({"scope":"syntaxCandidate","framework":framework,"registrationVerified":false})
            );
        }
    }
    let d = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    // The existing Fabric fixture admits comments in TypeScript. Move the
    // declaration on its own physical line without changing the call or imports.
    let path = "spec/MyViewNativeComponent.ts";
    write_lane(d.path(), &all["fabric-authority"]);
    let old = snapshot(d.path(), &mut store);
    let old_nodes = generated(&old);
    assert_eq!(old_nodes.len(), 1);
    assert_eq!(tag(old_nodes[0]), "fabric-spec");
    assert_eq!(
        (old_nodes[0].start_line, old_nodes[0].start_column),
        (4, 52)
    );
    let id = old_nodes[0].id.clone();
    edit(d.path(), path, |s| {
        s.replace("export default ", "/* 😀 */ export default ")
    });
    let edited = fs::read_to_string(d.path().join(path)).unwrap();
    let syntax = inspect("fabric", path, &edited).unwrap();
    let fragment = syntax.nodes.iter().find(|n| n.kind == "component").unwrap();
    assert_eq!((fragment.start_line, fragment.start_column), (4, 61));
    assert_eq!(fragment.id, old_id(fragment, "fabric-spec"));
    let changed = snapshot(d.path(), &mut store);
    let changed_nodes = generated(&changed);
    assert_eq!(changed_nodes.len(), 1);
    let n = changed_nodes[0];
    assert_eq!(tag(n), "fabric-spec");
    assert_eq!((n.start_line, n.start_column), (4, 61)); // +9 UTF-16 units, not bytes.
    assert_eq!(n.id, expected_id(n));
    assert_ne!(n.id, id);
    assert_names_at_source_spans(&changed, d.path());
    assert_eq!(links(&old), links(&changed));
    let before = bounded_framework_id(
        "expo-module",
        &[
            "method",
            "a:expo-module:b",
            "expo-module",
            "c",
            "n",
            "6",
            "19",
        ],
    )
    .unwrap();
    let after = bounded_framework_id(
        "expo-module",
        &[
            "method",
            "a",
            "expo-module",
            "b:expo-module:c",
            "n",
            "6",
            "19",
        ],
    )
    .unwrap();
    assert_ne!(before, after); // delimiter concatenation would have collided.
    write_lane(d.path(), &all["fabric-authority"]);
    assert_eq!(snapshot(d.path(), &mut store), old);
}
