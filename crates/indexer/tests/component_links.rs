use cg_core::{Snapshot, Store};
use cg_indexer::index;
use std::{fs, path::Path};
use tempfile::tempdir;
fn put(root: &Path, path: &str, data: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap()
}
fn outgoing(s: &Snapshot, from: &str) -> Vec<String> {
    let f = s.files.iter().find(|f| f.path == from).unwrap();
    let mut result = f
        .edges
        .iter()
        .filter(|e| e.kind == "references")
        .filter_map(|e| {
            s.files
                .iter()
                .flat_map(|x| &x.nodes)
                .find(|n| n.id == e.target && n.kind == "component")
        })
        .map(|n| n.qualified_name.clone())
        .collect::<Vec<_>>();
    result.sort();
    result.dedup();
    result
}
#[test]
fn template_tags_require_in_scope_value_import_and_generated_default() {
    let d = tempdir().unwrap();
    for(p, s)in [
    ("lib/Card.vue","<template><article/></template>"),
    ("other/Card.vue","<template><p/></template>"),
    ("lib/Tile.svelte","<p>Tile</p>"),
    ("barrel.ts","export { default as Renamed } from './lib/Card.vue'"),
    ("App.vue","<script setup lang='ts'>import {Renamed as ThisCard} from './barrel'; import type TypeCard from './other/Card.vue';</script>\n<template><this-card/><TypeCard/><Card/></template>"),
    ("App.svelte","<script>import Card from './lib/Tile.svelte';</script>\n<Card/>"),
    ("App.astro","---\nimport Tile from './lib/Tile.svelte';\n---\n<Tile/>"),
    ("Normal.vue","<script>import Card from './lib/Card.vue';</script><template><Card/></template>"),
    ("Loop.svelte","<script>import Card from './lib/Tile.svelte'</script>\n{#each cards as Card}<Card/>{/each}"),
    ("Client.astro","<script>import Tile from './lib/Tile.svelte'</script><Tile/>"),
    ("Inert.vue","<!-- <script setup>import Card from './lib/Card.vue'</script> --><template><Card/></template>"),
    ]{ put(d.path(),p,s) }
    let mut st = Store::memory().unwrap();
    index(&mut st, d.path(), "templates", &Default::default()).unwrap();
    let s = st.snapshot("templates").unwrap().unwrap();
    for (p, want) in [
        ("App.vue", "lib/Card.vue::Card"),
        ("App.svelte", "lib/Tile.svelte::Tile"),
        ("App.astro", "lib/Tile.svelte::Tile"),
    ] {
        assert_eq!(outgoing(&s, p), vec![want], "{p}");
    }
    for p in ["Normal.vue", "Loop.svelte", "Client.astro", "Inert.vue"] {
        assert!(outgoing(&s, p).is_empty(), "{p}")
    }
    fs::remove_file(d.path().join("lib/Card.vue")).unwrap();
    index(&mut st, d.path(), "templates", &Default::default()).unwrap();
    assert!(outgoing(&st.snapshot("templates").unwrap().unwrap(), "App.vue").is_empty());
}

#[test]
fn normal_vue_and_separate_script_scopes_resolve_only_their_own_imports() {
    let d = tempdir().unwrap();
    put(d.path(), "lib/util.ts", "export function realRun(){}");
    put(
        d.path(),
        "lib/index.ts",
        "export {realRun as run} from './util'",
    );
    put(
        d.path(),
        "App.vue",
        r#"<script lang="ts">import {run} from './lib';
export default { mounted() { run(); }, masked(run:()=>void) { run(); } };</script>
<script setup>function separate() { run(); }</script>
<template><article/></template>"#,
    );
    let mut st = Store::memory().unwrap();
    index(&mut st, d.path(), "v", &Default::default()).unwrap();
    let snap = st.snapshot("v").unwrap().unwrap();
    let app = snap.files.iter().find(|f| f.path == "App.vue").unwrap();
    let target = snap
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .find(|n| n.name == "realRun")
        .unwrap();
    let calls = app
        .edges
        .iter()
        .filter(|e| e.kind == "calls" && e.target == target.id)
        .collect::<Vec<_>>();
    assert_eq!(calls.len(), 1, "{calls:?} {:#?}", app.references);
    assert!(app
        .nodes
        .iter()
        .any(|n| n.id == calls[0].source && (n.name == "mounted" || n.kind == "file")));
}
