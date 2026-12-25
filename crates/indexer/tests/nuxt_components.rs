//! Explicit Nuxt default component path hints; no package installation or runtime registry.
#![cfg(unix)]
use cg_core::{Edge, Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use serde_json::json;
use std::{fs, path::Path};

const PACKAGE: &str = r#"{"name":"fixture-nuxt","private":true,"dependencies":{"nuxt":"^3.15.0"}}"#;
const CONFIG: &str = "export default defineNuxtConfig({})\n";
const GRID: &str = "<template>\n  <div><MediaCard :item=\"i\" /></div>\n</template>\n<script setup>const i = {}</script>\n";
const CARD: &str =
    "<template><div>card</div></template>\n<script setup>defineProps(['item'])</script>\n";
const SOURCE: &str = "components/Grid.vue";
const TARGET: &str = "components/media/Card.vue";
const BASIS: &str = "nuxt-default-component-path";
fn put(root: &Path, path: &str, body: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}
fn seed(root: &Path) {
    put(root, SOURCE, GRID);
    put(root, TARGET, CARD);
    put(root, "nuxt.config.ts", CONFIG);
}
fn snapshot(st: &mut Store, root: &Path) -> Snapshot {
    index(st, root, "r", &Default::default()).unwrap();
    st.snapshot("r").unwrap().unwrap()
}
fn hints(s: &Snapshot) -> Vec<&Edge> {
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["basis"] == BASIS)
        .collect()
}
fn assert_hint(s: &Snapshot) {
    let edges = hints(s);
    assert_eq!(edges.len(), 1, "{edges:?}");
    let e = edges[0];
    let source = s.files.iter().find(|f| f.path == SOURCE).unwrap();
    let target = s.files.iter().find(|f| f.path == TARGET).unwrap();
    assert_eq!(
        e.source,
        source
            .nodes
            .iter()
            .find(|n| n.kind == "component")
            .unwrap()
            .id
    );
    assert_eq!(
        e.target,
        target
            .nodes
            .iter()
            .find(|n| n.kind == "component")
            .unwrap()
            .id
    );
    let r = source
        .references
        .iter()
        .find(|r| r.reference_name == "MediaCard")
        .unwrap();
    assert_eq!((e.line, e.column), (Some(r.line), Some(r.column)));
    assert_eq!((r.line, r.column), (2, 8));
    assert_eq!(e.kind, "possible_module_source_target");
    assert_eq!(e.provenance, "heuristic");
    assert_eq!(
        e.metadata,
        json!({"basis":BASIS,"alias":"MediaCard","runtimeVerified":false})
    );
}
#[test]
fn nuxt_default_component_hint_is_revision_bound_and_retracts_on_manifest_changes() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    let mut st = Store::memory().unwrap();
    let before = snapshot(&mut st, root);
    let raw = st.raw_cache("r").unwrap();
    assert!(hints(&before).is_empty());
    put(root, "package.json", PACKAGE);
    let after = snapshot(&mut st, root);
    assert_hint(&after);
    assert_ne!(after.revision, before.revision);
    assert_eq!(raw, st.raw_cache("r").unwrap());
    for (a, b) in after.files.iter().zip(&before.files) {
        assert_eq!(a.path, b.path);
        assert_eq!(a.nodes, b.nodes);
        assert_eq!(a.references, b.references);
        assert!(a.source.is_none());
        assert_eq!(
            a.edges
                .iter()
                .filter(|e| e.metadata["basis"] != BASIS)
                .collect::<Vec<_>>(),
            b.edges.iter().collect::<Vec<_>>()
        );
    }
    let view = st
        .query(Some("r"), "node", &json!({"file":TARGET,"symbols":true}))
        .unwrap();
    assert_eq!(view["localDependentFiles"], json!([SOURCE]));
    let impact = st
        .query(
            Some("r"),
            "impact",
            &json!({"symbol":"Card","file":TARGET,"depth":2}),
        )
        .unwrap();
    assert!(impact["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["filePath"] == SOURCE));
    assert_eq!(snapshot(&mut Store::memory().unwrap(), root), after);
    assert!(
        !index(&mut st, root, "r", &IndexOptions::default())
            .unwrap()
            .published
    );
    fs::remove_file(root.join("package.json")).unwrap();
    assert_eq!(snapshot(&mut st, root), before);
    put(root, "package.json", PACKAGE);
    assert_eq!(snapshot(&mut st, root), after);
    fs::remove_file(root.join("nuxt.config.ts")).unwrap();
    let no_config = snapshot(&mut st, root);
    assert_hint(&no_config);
    put(root, "nuxt.config.ts", CONFIG);
    assert_eq!(snapshot(&mut st, root), after);
}
#[test]
fn nuxt_hint_abstains_for_conflicts_and_preserves_explicit_import() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    put(root, "package.json", PACKAGE);
    let mut st = Store::memory().unwrap();
    let base = snapshot(&mut st, root);
    assert_hint(&base);
    for (p, body) in [
        ("components/MediaCard.vue", CARD),
        ("components/media/package.json", "{}"),
        ("nuxt.config.mjs", "export default {}"),
        ("plugins/local.ts", "export const local = 1"),
        ("layers/local.ts", "export const local = 1"),
    ] {
        put(root, p, body);
        assert!(hints(&snapshot(&mut st, root)).is_empty(), "{p}");
        fs::remove_file(root.join(p)).unwrap();
        if p.starts_with("plugins/") || p.starts_with("layers/") {
            fs::remove_dir(root.join(p.split('/').next().unwrap())).unwrap();
        }
        assert_eq!(snapshot(&mut st, root), base);
    }
    put(root, ".gitignore", "components/MediaCard.vue\n");
    put(root, "components/MediaCard.vue", CARD);
    let ignored = snapshot(&mut st, root);
    assert!(!ignored
        .files
        .iter()
        .any(|f| f.path == "components/MediaCard.vue"));
    assert!(hints(&ignored).is_empty());
    fs::remove_file(root.join("components/MediaCard.vue")).unwrap();
    fs::remove_file(root.join(".gitignore")).unwrap();
    assert_eq!(snapshot(&mut st, root), base);
    for declaration in [
        "export default defineNuxtConfig({components: false})",
        "export default defineNuxtConfig({ srcDir: 'other' })",
    ] {
        put(root, "nuxt.config.ts", declaration);
        assert!(hints(&snapshot(&mut st, root)).is_empty());
    }
    put(root, "nuxt.config.ts", CONFIG);
    for manifest in [
        r#"{"dependencies":{"vue":"^3.5.0"}}"#,
        r#"{"dependencies":{"nuxt":"^4.0.0"}}"#,
        r#"{"dependencies":{"nuxt":"^3.15.0"},"workspaces":["packages/*"]}"#,
    ] {
        put(root, "package.json", manifest);
        assert!(hints(&snapshot(&mut st, root)).is_empty());
    }
    put(root, "package.json", PACKAGE);
    for local in ["const MediaCard = {}", r"const \u004dediaCard = {}"] {
        put(root, SOURCE, &GRID.replace("const i = {}", local));
        assert!(hints(&snapshot(&mut st, root)).is_empty(), "{local}");
    }
    for separator in ["\n", "\t"] {
        let slot = format!(
            "<template><OtherComponent{separator}#default=\"{{ MediaCard }}\"><MediaCard /></OtherComponent></template>"
        );
        put(root, SOURCE, &slot);
        assert!(hints(&snapshot(&mut st, root)).is_empty(), "{slot}");
    }
    put(
        root,
        SOURCE,
        &GRID.replace(
            "const i = {}",
            "import MediaCard from './media/Card.vue'; const i = {}",
        ),
    );
    let explicit = snapshot(&mut st, root);
    assert!(hints(&explicit).is_empty());
    let source = explicit.files.iter().find(|f| f.path == SOURCE).unwrap();
    let target = explicit.files.iter().find(|f| f.path == TARGET).unwrap();
    let id = &target
        .nodes
        .iter()
        .find(|n| n.kind == "component")
        .unwrap()
        .id;
    assert!(source
        .edges
        .iter()
        .any(|e| &e.target == id && e.metadata["basis"] == "esm-component-export"));
    put(root, SOURCE, GRID);
    assert_eq!(snapshot(&mut st, root), base);
}
#[test]
fn nuxt_hint_refuses_unsafe_component_entries_and_covered_endpoints() {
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
    struct Artifact {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    use std::os::unix::fs::symlink;
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    put(root, "package.json", PACKAGE);
    let mut st = Store::memory().unwrap();
    let base = snapshot(&mut st, root);
    assert_hint(&base);
    let outside = tempfile::tempdir().unwrap();
    put(outside.path(), "MediaCard.vue", CARD);
    symlink(
        outside.path().join("MediaCard.vue"),
        root.join("components/MediaCard.vue"),
    )
    .unwrap();
    assert!(hints(&snapshot(&mut st, root)).is_empty());
    fs::remove_file(root.join("components/MediaCard.vue")).unwrap();
    fs::hard_link(root.join(TARGET), root.join("components/MediaCard.vue")).unwrap();
    assert!(hints(&snapshot(&mut st, root)).is_empty());
    fs::remove_file(root.join("components/MediaCard.vue")).unwrap();
    assert_eq!(snapshot(&mut st, root), base);
    let artifact = outside.path().join("index.scip");
    for p in [SOURCE, TARGET] {
        fs::write(
            &artifact,
            Artifact {
                docs: vec![Doc {
                    path: p.into(),
                    text: fs::read_to_string(root.join(p)).unwrap(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        index(
            &mut st,
            root,
            "r",
            &IndexOptions {
                scip: vec![artifact.clone()],
                no_scip_guard: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(hints(&st.snapshot("r").unwrap().unwrap()).is_empty());
    }
    index(
        &mut st,
        root,
        "r",
        &IndexOptions {
            no_scip_guard: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_hint(&st.snapshot("r").unwrap().unwrap());
}
