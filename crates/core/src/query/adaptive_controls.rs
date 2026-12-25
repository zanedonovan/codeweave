//! Exercise the real published SQLite graph and the explore projection, without
//! process-wide environment changes or a parser/runtime dependency.
use super::*;
use crate::{Edge, GraphFile, Snapshot};

const REPO: &str = "adaptive";
const Q: &str = "dispatch proceed handleLogging Base Bridge Cache Retry keep";
const LIMIT: usize = 19_500;

fn node(id: &str, name: &str, kind: &str, path: &str, start: u32, end: u32) -> Node {
    Node {
        id: id.into(),
        name: name.into(),
        qualified_name: name.into(),
        kind: kind.into(),
        file_path: path.into(),
        language: "typescript".into(),
        start_line: start,
        end_line: end,
        signature: (kind == "method" || kind == "function").then(|| format!("{name}(): void")),
        ..Default::default()
    }
}
fn edge(from: &str, to: &str, kind: &str, line: u32, column: u32) -> Edge {
    Edge {
        source: from.into(),
        target: to.into(),
        kind: kind.into(),
        line: Some(line),
        column: Some(column),
        provenance: "heuristic".into(),
        ..Default::default()
    }
}
fn file(path: &str, nodes: Vec<Node>, edges: Vec<Edge>, source: &str) -> GraphFile {
    GraphFile {
        path: path.into(),
        language: "typescript".into(),
        source: Some(source.into()),
        nodes,
        edges,
        ..Default::default()
    }
}
fn fixture() -> Snapshot {
    let dispatch = file(
        "dispatch.ts",
        vec![node(
            "dispatch",
            "dispatch",
            "function",
            "dispatch.ts",
            1,
            4,
        )],
        vec![
            edge("dispatch", "proceed", "calls", 3, 2),
            edge("dispatch", "proceed", "calls", 2, 2),
        ],
        "function dispatch() {\n  proceed();\n  proceed();\n}\n",
    );
    let base = file(
        "base.ts",
        vec![
            node("base", "Base", "class", "base.ts", 1, 5),
            node("keep", "keep", "method", "base.ts", 2, 2),
            node("other", "other", "method", "base.ts", 3, 3),
        ],
        vec![
            edge("base", "keep", "contains", 2, 2),
            edge("base", "other", "contains", 3, 2),
        ],
        "class Base {\n  keep() { /* core behavior */ }\n  other() { /* unrelated base helper */ }\n}\n",
    );
    let subclass = |id, name, path, method, method_name, body: &str, calls: Vec<Edge>| {
        let mut edges = vec![
            edge(id, "base", "extends", 1, 9),
            edge(id, method, "contains", 2, 2),
        ];
        edges.extend(calls);
        file(
            path,
            vec![
                node(id, name, "class", path, 1, 5),
                node(method, method_name, "method", path, 2, 4),
            ],
            edges,
            body,
        )
    };
    let bridge = subclass(
        "bridge",
        "Bridge",
        "bridge.ts",
        "proceed",
        "proceed",
        "class Bridge extends Base {\n  proceed() {\n    handleLogging();\n  }\n}\n",
        vec![edge("proceed", "log", "calls", 3, 4)],
    );
    let cache = subclass(
        "cache", "Cache", "cache.ts", "cache_check", "check",
        "class Cache extends Base {\n  check() {\n    /* easily summarized cache behavior */\n  }\n}\n",
        vec![],
    );
    let retry = subclass(
        "retry", "Retry", "retry.ts", "retry_check", "check",
        "class Retry extends Base {\n  check() {\n    /* easily summarized retry behavior */\n  }\n}\n",
        vec![],
    );
    let log = file(
        "logging.ts",
        vec![node("log", "handleLogging", "function", "logging.ts", 1, 2)],
        vec![],
        "function handleLogging() { /* logging body */\n}\n",
    );
    Snapshot {
        repo: REPO.into(),
        revision: "fixture".into(),
        files: vec![dispatch, base, bridge, cache, retry, log],
    }
}
fn publish(snapshot: &Snapshot) -> Store {
    let mut store = Store::memory().unwrap();
    store.replace(snapshot).unwrap();
    store
}
fn args() -> Value {
    json!({"query":Q,"maxFiles":12})
}
fn original(store: &Store) -> Value {
    // Same bounded pre-adaptation retrieve/fit path as the public API.
    let budget = Budget::for_repo(&store.db, REPO).unwrap();
    let mut view = explore(&store.db, REPO, &args(), budget).unwrap();
    view["repo"] = json!(REPO);
    view["revision"] = json!("fixture");
    view["revisions"] = json!({"adaptive":"fixture"});
    budget.fit(&mut view).unwrap();
    view
}
fn adapted(store: &Store, before: &Value, query: &str, max: usize) -> Value {
    let mut after = before.clone();
    crate::adaptive_context::adapt(&store.db, REPO, query, &mut after, max).unwrap();
    after
}
fn by_id<'a>(view: &'a Value, id: &str) -> &'a Value {
    view["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == id)
        .unwrap_or_else(|| panic!("missing selected {id}"))
}
fn assert_counted(view: &Value) {
    let ns = view["nodes"].as_array().unwrap();
    assert_eq!(
        view["sourceBytes"],
        ns.iter()
            .filter_map(|n| n["code"]["text"].as_str())
            .map(str::len)
            .sum::<usize>()
    );
    let sourced: BTreeSet<_> = ns
        .iter()
        .filter(|n| n["code"]["text"].as_str().is_some_and(|s| !s.is_empty()))
        .map(|n| n["filePath"].as_str().unwrap())
        .collect();
    assert_eq!(view["counts"]["filesWithSource"], sourced.len());
    assert_eq!(view["counts"]["nodes"], ns.len());
}

#[test]
fn adaptive_projection_preserves_spine_and_focus_while_summarizing_siblings() {
    let store = publish(&fixture());
    let before = original(&store);
    let after = adapted(&store, &before, Q, LIMIT);
    assert_eq!(
        after["adaptiveSpineFiles"],
        json!(["bridge.ts", "dispatch.ts", "logging.ts"])
    );
    assert_eq!(
        after["adaptiveSpineSites"],
        json!([
            {"from":"dispatch","to":"proceed","line":2,"column":2,"kind":"calls","repo":REPO},
            {"from":"proceed","to":"log","line":3,"column":4,"kind":"calls","repo":REPO}
        ])
    );
    for id in ["dispatch", "proceed", "log", "keep"] {
        let prior = &by_id(&before, id)["code"];
        assert_eq!(prior["available"], true, "{id}");
        assert_eq!(&by_id(&after, id)["code"], prior, "{id}");
    }
    for (id, presentation) in [
        ("base", "focused"),
        ("cache", "signatures"),
        ("retry", "signatures"),
    ] {
        assert_eq!(by_id(&before, id)["code"]["available"], true);
        let code = &by_id(&after, id)["code"];
        assert_eq!(code["available"], false);
        assert_eq!(code["presentation"], presentation);
        assert_eq!(code["familyId"], "base");
        assert!(code.get("text").is_none());
    }
    for (path, member) in [
        ("base.ts", "keep"),
        ("cache.ts", "check"),
        ("retry.ts", "check"),
    ] {
        assert!(after["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["filePath"] == path
                && n["code"]["members"]
                    .as_array()
                    .is_some_and(|ms| ms
                        .iter()
                        .any(|m| m["name"] == member
                            && m["signature"] == format!("{member}(): void")))));
    }
    assert_eq!(after["edges"], before["edges"]);
    assert_eq!(after["counts"]["files"], before["counts"]["files"]);
    assert!(after["sourceBytes"].as_u64().unwrap() < before["sourceBytes"].as_u64().unwrap());
    assert_counted(&before);
    assert_counted(&after);
    assert!(serde_json::to_vec(&after).unwrap().len() <= LIMIT);

    // Public entry point (the documented opt-out is respected if externally set).
    let public = store.query(Some(REPO), "explore", &args()).unwrap();
    if std::env::var("SPANNERCG_ADAPTIVE_EXPLORE").as_deref() != Ok("0") {
        assert_eq!(public["adaptiveSpineSites"], after["adaptiveSpineSites"]);
        assert_eq!(
            by_id(&public, "cache")["code"]["presentation"],
            "signatures"
        );
    }
    assert_counted(&public);
}

#[test]
fn adaptive_projection_withholds_unproved_chains_without_displacing_selected_code() {
    let base = fixture();
    for variant in [
        "missing",
        "ambiguous",
        "duplicate-name",
        "virtual",
        "outside",
        "no-column",
        "site-limit",
    ] {
        let mut snapshot = base.clone();
        let es = &mut snapshot.files[0].edges;
        match variant {
            "missing" => es.clear(),
            "ambiguous" => es.push(edge("dispatch", "log", "calls", 2, 1)),
            // Add a distinct named endpoint chain instead of merely a redundant shortcut.
            "duplicate-name" => {
                let mut decoy = snapshot.files[5].clone();
                decoy.path = "decoy.ts".into();
                decoy.nodes[0].file_path = decoy.path.clone();
                decoy.nodes[0].id = "log-decoy".into();
                snapshot.files.push(decoy);
            }
            "virtual" => es
                .iter_mut()
                .for_each(|e| e.metadata = json!({"dispatch":"possible-virtual"})),
            "outside" => es.iter_mut().for_each(|e| e.line = Some(9)),
            "no-column" => es.iter_mut().for_each(|e| e.column = None),
            "site-limit" => {
                es.extend((0..65).map(|c| edge("dispatch", "proceed", "calls", 2, c + 8)))
            }
            _ => unreachable!(),
        }
        if variant == "ambiguous" {
            snapshot.files[5]
                .edges
                .push(edge("log", "proceed", "calls", 1, 1));
        }
        let store = publish(&snapshot);
        let before = original(&store);
        assert_eq!(adapted(&store, &before, Q, LIMIT), before, "{variant}");
    }
    let store = publish(&base);
    let before = original(&store);
    assert_eq!(adapted(&store, &before, "dispatch proceed", LIMIT), before);
}

#[test]
fn adaptive_projection_retains_unproved_families_and_unavailable_sources() {
    for variant in [
        "mixed-types",
        "two-parents",
        "bad-parent-site",
        "duplicate-base",
        "missing-member-owner",
        "multiple-member-owners",
        "unique-requested-override",
        "unretained",
        "member-bound",
        "implementer-bound",
    ] {
        let mut snapshot = fixture();
        match variant {
            "mixed-types" => snapshot.files[3]
                .nodes
                .push(node("extra", "Extra", "class", "cache.ts", 1, 5)),
            "two-parents" => snapshot.files[3]
                .edges
                .push(edge("cache", "bridge", "extends", 1, 12)),
            "bad-parent-site" => snapshot.files[3].edges[0].line = Some(99),
            "duplicate-base" => {
                let mut n = node("base-decoy", "Base", "class", "decoy.ts", 1, 2);
                n.qualified_name = "Other::Base".into();
                snapshot
                    .files
                    .push(file("decoy.ts", vec![n], vec![], "class Base {}\n"));
            }
            "missing-member-owner" => {
                snapshot.files[3].edges.pop();
            }
            "multiple-member-owners" => {
                snapshot.files[3]
                    .edges
                    .push(edge("base", "cache_check", "contains", 2, 2))
            }
            "unique-requested-override" => {
                snapshot.files[3].nodes[1].name = "keep".into();
                snapshot.files[3].nodes[1].qualified_name = "Cache::keep".into();
                snapshot.files[3].nodes[1].signature = Some("keep(): void".into());
                snapshot.files[3].source = snapshot.files[3]
                    .source
                    .as_ref()
                    .map(|s| s.replace("check()", "keep()"));
                snapshot.files[1].nodes[1].name = "keepBase".into();
                snapshot.files[1].nodes[1].qualified_name = "Base::keepBase".into();
                snapshot.files[1].nodes[1].signature = Some("keepBase(): void".into());
                snapshot.files[1].source = snapshot.files[1]
                    .source
                    .as_ref()
                    .map(|s| s.replace("keep()", "keepBase()"));
            }
            "unretained" => snapshot.files[3].source = None,
            "member-bound" => snapshot.files[3].nodes.extend((0..96).map(|i| {
                node(
                    &format!("extra{i}"),
                    &format!("extra{i}"),
                    "method",
                    "cache.ts",
                    2,
                    2,
                )
            })),
            "implementer-bound" => {
                for i in 0..31 {
                    let name = format!("Extra{i}");
                    let path = format!("extra{i}.ts");
                    snapshot.files.push(file(
                        &path,
                        vec![node(&name, &name, "class", &path, 1, 2)],
                        vec![edge(&name, "base", "extends", 1, 2)],
                        "class Other extends Base {}\n",
                    ));
                }
            }
            _ => unreachable!(),
        }
        let store = publish(&snapshot);
        let before = original(&store);
        let after = adapted(&store, &before, Q, LIMIT);
        let prior = &by_id(&before, "cache")["code"];
        assert_eq!(
            prior["available"],
            variant != "unretained",
            "fixture precondition {variant}"
        );
        assert_eq!(&by_id(&after, "cache")["code"], prior, "{variant}");
        assert_counted(&after);
    }
}

#[test]
fn adaptive_projection_overflow_and_missing_focused_body_leave_original_sections() {
    let mut snapshot = fixture();
    // A real indexed family can contribute many long signatures not already
    // selected in the view. Metadata is optional; never displace ranked source.
    for i in 0..18 {
        let id = format!("auxiliary{i}");
        let mut n = node(&id, &id, "method", "cache.ts", 2, 2);
        n.signature = Some(format!(
            "{}({}): void",
            id,
            "parameter: LongType, ".repeat(20)
        ));
        snapshot.files[3].nodes.push(n);
        snapshot.files[3]
            .edges
            .push(edge("cache", &id, "contains", 2, 2));
    }
    let store = publish(&snapshot);
    let before = original(&store);
    let original_bytes = serde_json::to_vec(&before).unwrap().len();
    let expanded = adapted(&store, &before, Q, LIMIT * 2);
    assert!(expanded.get("adaptiveSpineSites").is_some());
    assert!(serde_json::to_vec(&expanded).unwrap().len() > original_bytes);
    assert_eq!(adapted(&store, &before, Q, original_bytes), before);

    // Reproduce a normal prior budget decision: the base method's identity
    // exists, but its source body is unavailable; a focus promise is unsafe.
    let store = publish(&fixture());
    let mut before = original(&store);
    let keep = before["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|n| n["id"] == "keep")
        .unwrap();
    keep["code"] = json!({"available":false,"reason":"context byte budget"});
    crate::explore_budget::account(&mut before).unwrap();
    let after = adapted(&store, &before, Q, LIMIT);
    assert_eq!(
        by_id(&after, "base")["code"],
        by_id(&before, "base")["code"]
    );
    assert_eq!(
        by_id(&after, "keep")["code"],
        by_id(&before, "keep")["code"]
    );
    assert_eq!(by_id(&after, "cache")["code"]["presentation"], "signatures");
    assert_counted(&after);

    let mut snapshot = fixture();
    for file in &mut snapshot.files {
        file.source = None;
    }
    let store = publish(&snapshot);
    let before = original(&store);
    assert_eq!(before["sourceBytes"], 0);
    assert_eq!(adapted(&store, &before, Q, LIMIT), before);
}
