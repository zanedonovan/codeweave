//! Exercise the renderer against real current indexed witness payloads. The
//! transport is covered separately by verification/explore_flow30/public.py;
//! these controls concentrate on exact display validation and budget fallback.
use super::*;
use cg_core::Store;
use cg_indexer::{index, IndexOptions};
use serde_json::json;
use std::fs;

const PIPELINE: &str = "export function stepOne() { return stepTwo(); }\nexport function stepTwo() { return stepThree(); }\nexport function stepThree() { return 3; }";
const BUS: &str = "type Handler = (p: unknown) => void;\nexport class EventBus {\n  private listeners: Record<string, Handler[]> = {};\n  on(event: string, fn: Handler) { (this.listeners[event] ??= []).push(fn); }\n  emit(event: string, payload: unknown) { for (const fn of this.listeners[event] ?? []) fn(payload); }\n}\nexport const bus = new EventBus();";
const BILLING: &str = "import { bus } from './bus';\nexport function settleInvoice(payload: unknown) { return payload; }\nbus.on('invoice.settled', settleInvoice);";
const CHECKOUT: &str = "import { bus } from './bus';\nexport function completeCheckout(order: unknown) {\n  bus.emit('invoice.settled', order);\n}";
const FLOW_QUERY: &str = "stepOne stepThree";
const EVENT_QUERY: &str = "completeCheckout settleInvoice";
const FLOW_HEADING: &str = "**Flow** (static indexed call sites; not runtime order)";
const EVENT_PREFIX: &str = "registration execution unverified";

fn archive(retained: bool) -> Store {
    let dir = tempfile::tempdir().unwrap();
    // Same exact source fixtures as the existing transport proof.
    for (path, body) in [
        ("pipeline.ts", PIPELINE),
        ("bus.ts", BUS),
        ("billing.ts", BILLING),
        ("checkout.ts", CHECKOUT),
    ] {
        fs::write(dir.path().join(path), body).unwrap();
    }
    let mut store = Store::memory().unwrap();
    index(
        &mut store,
        dir.path(),
        "r",
        &IndexOptions {
            store_source: retained,
            ..Default::default()
        },
    )
    .unwrap();
    store
}
fn query(store: &Store, q: &str) -> Value {
    store
        .query(Some("r"), "explore", &json!({"query":q}))
        .unwrap()
}
fn markdown(v: &Value) -> String {
    render("explore", v, true).unwrap()
}
fn named<'a>(v: &'a Value, id: &Value) -> &'a Value {
    v["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["repo"] == "r" && n["id"] == *id)
        .unwrap()
}
fn site_rows<'a>(md: &'a str, heading: &str) -> Vec<&'a str> {
    md.split_once(heading)
        .unwrap()
        .1
        .trim_start_matches('\n')
        .lines()
        .take_while(|line| line.starts_with("- "))
        .collect()
}

#[test]
fn actual_flow_and_event_markdown_preserve_source_coordinates_and_retention() {
    for retained in [true, false] {
        let store = archive(retained);
        let flow = query(&store, FLOW_QUERY);
        let sites = flow["staticFlow"]["sites"].as_array().unwrap();
        assert_eq!(sites.len(), 2);
        assert_eq!(flow["staticFlow"]["runtimeVerified"], false);
        for (i, (from, to)) in [("stepOne", "stepTwo"), ("stepTwo", "stepThree")]
            .into_iter()
            .enumerate()
        {
            let site = &sites[i];
            assert_eq!(named(&flow, &site["from"])["name"], from);
            assert_eq!(named(&flow, &site["to"])["name"], to);
            let line = i + 1;
            let col = PIPELINE
                .lines()
                .nth(i)
                .unwrap()
                .find(&format!("{to}()"))
                .unwrap();
            assert_eq!(site["line"], line);
            assert_eq!(site["column"], col);
        }
        let text = markdown(&flow);
        let rows = site_rows(&text, FLOW_HEADING);
        assert_eq!(rows.len(), 2);
        for (i, (from, to)) in [("stepOne", "stepTwo"), ("stepTwo", "stepThree")]
            .into_iter()
            .enumerate()
        {
            assert!(rows[i].contains(from) && rows[i].contains(to));
            assert!(rows[i].ends_with(&format!(
                "@ pipeline\\.ts:{}:{} (zero-based column)",
                sites[i]["line"], sites[i]["column"]
            )));
        }
        assert_eq!(
            query(&store, FLOW_QUERY),
            flow,
            "rendering must not alter typed evidence"
        );
        assert_eq!(text.contains("**Source Code**"), retained);

        let event = query(&store, EVENT_QUERY);
        let witness = &event["eventDispatch"];
        assert_eq!(witness["registrationExecutionVerified"], false);
        let sites = witness["sites"].as_array().unwrap();
        assert_eq!(sites.len(), 1);
        let site = &sites[0];
        assert_eq!(named(&event, &site["from"])["name"], "completeCheckout");
        assert_eq!(named(&event, &site["to"])["name"], "settleInvoice");
        assert_eq!(
            (site["line"].as_u64(), site["column"].as_u64()),
            (Some(3), Some(2))
        );
        assert_eq!(
            site["registration"],
            json!({"filePath":"billing.ts","line":3,"column":0})
        );
        if retained {
            assert_eq!(site["eventKey"], "invoice.settled");
        } else {
            assert!(site.get("eventKey").is_none());
        }
        let text = markdown(&event);
        let key = if retained { " invoice\\.settled" } else { "" };
        let expected=format!("- completeCheckout → settleInvoice [possible event{key}; registration execution unverified] @ checkout\\.ts:3:2; registration billing\\.ts:3:0 (zero-based columns)");
        assert!(text.lines().any(|line| line == expected), "{text}");
        assert_eq!(text.contains("invoice\\.settled"), retained);
        assert_eq!(query(&store, EVENT_QUERY), event);
        assert_eq!(text.contains("**Source Code**"), retained);
    }
}

#[test]
fn malformed_flow_and_event_witnesses_are_not_partially_rendered() {
    let store = archive(true);
    let flow = query(&store, FLOW_QUERY);
    let event = query(&store, EVENT_QUERY);
    assert!(markdown(&flow).contains(FLOW_HEADING));
    assert!(markdown(&event).contains(EVENT_PREFIX));

    for (field, value) in [
        ("kind", json!("calls")),
        ("runtimeVerified", json!(true)),
        ("repo", json!("foreign")),
    ] {
        let mut v = flow.clone();
        v["staticFlow"][field] = value;
        let text = markdown(&v);
        assert!(!text.contains(FLOW_HEADING));
        assert!(text.contains("**Source Code**"));
    }
    for variant in [
        "missing-column",
        "zero-line",
        "outside-span",
        "self",
        "broken-chain",
        "cycle",
        "short",
        "too-long",
        "missing-endpoint",
        "foreign-endpoint",
        "wrong-kind",
    ] {
        let mut v = flow.clone();
        let first = v["staticFlow"]["sites"][0].clone();
        let last = v["staticFlow"]["sites"][1].clone();
        match variant {
            "missing-column" => {
                v["staticFlow"]["sites"][1]
                    .as_object_mut()
                    .unwrap()
                    .remove("column");
            }
            "zero-line" => v["staticFlow"]["sites"][1]["line"] = json!(0),
            "outside-span" => v["staticFlow"]["sites"][1]["line"] = json!(99),
            "self" => v["staticFlow"]["sites"][1]["to"] = last["from"].clone(),
            "broken-chain" => v["staticFlow"]["sites"][1]["from"] = first["from"].clone(),
            "cycle" => v["staticFlow"]["sites"][1]["to"] = first["from"].clone(),
            "short" => v["staticFlow"]["sites"] = json!([first]),
            "too-long" => {
                v["staticFlow"]["sites"] = json!([first.clone(), last.clone(), first, last])
            }
            "missing-endpoint" => v["nodes"]
                .as_array_mut()
                .unwrap()
                .retain(|n| n["id"] != last["to"]),
            "foreign-endpoint" => {
                v["revisions"]["foreign"] = json!("foreign-revision");
                v["nodes"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|n| n["id"] == last["to"])
                    .unwrap()["repo"] = json!("foreign");
            }
            "wrong-kind" => {
                v["nodes"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|n| n["id"] == last["to"])
                    .unwrap()["kind"] = json!("method")
            }
            _ => unreachable!(),
        }
        let text = markdown(&v);
        assert!(!text.contains(FLOW_HEADING), "{variant}: {text}");
        assert!(
            text.contains("**Source Code**"),
            "{variant}: ranked source must survive"
        );
    }
    for (field, value) in [
        ("kind", json!("calls")),
        ("registrationExecutionVerified", json!(true)),
        ("repo", json!("foreign")),
    ] {
        let mut v = event.clone();
        v["eventDispatch"][field] = value;
        let text = markdown(&v);
        assert!(!text.contains(EVENT_PREFIX));
        assert!(text.contains("**Source Code**"));
    }
    for variant in [
        "missing-registration-column",
        "zero-line",
        "zero-registration-line",
        "outside-span",
        "wrong-registration-file",
        "too-many-sites",
        "partial-second",
        "missing-endpoint",
        "foreign-endpoint",
        "wrong-kind",
    ] {
        let mut v = event.clone();
        let site = v["eventDispatch"]["sites"][0].clone();
        match variant {
            "missing-registration-column" => {
                v["eventDispatch"]["sites"][0]["registration"]
                    .as_object_mut()
                    .unwrap()
                    .remove("column");
            }
            "zero-line" => v["eventDispatch"]["sites"][0]["line"] = json!(0),
            "zero-registration-line" => {
                v["eventDispatch"]["sites"][0]["registration"]["line"] = json!(0)
            }
            "outside-span" => v["eventDispatch"]["sites"][0]["line"] = json!(99),
            "wrong-registration-file" => {
                v["eventDispatch"]["sites"][0]["registration"]["filePath"] = json!("another.ts")
            }
            "too-many-sites" => v["eventDispatch"]["sites"] = json!(vec![site; 9]),
            "partial-second" => {
                let mut invalid = site.clone();
                invalid["registration"]["filePath"] = json!("another.ts");
                v["eventDispatch"]["sites"] = json!([site, invalid]);
            }
            "missing-endpoint" => v["nodes"]
                .as_array_mut()
                .unwrap()
                .retain(|n| n["id"] != site["to"]),
            "foreign-endpoint" => {
                v["revisions"]["foreign"] = json!("foreign-revision");
                v["nodes"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|n| n["id"] == site["to"])
                    .unwrap()["repo"] = json!("foreign");
            }
            "wrong-kind" => {
                v["nodes"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|n| n["id"] == site["to"])
                    .unwrap()["kind"] = json!("method")
            }
            _ => unreachable!(),
        }
        let text = markdown(&v);
        assert!(!text.contains(EVENT_PREFIX), "{variant}: {text}");
        assert!(
            text.contains("**Source Code**"),
            "{variant}: ranked source must survive"
        );
    }
    for invalid in ["", "<unsafe-event-key>", &"a".repeat(129)] {
        let mut v = event.clone();
        v["eventDispatch"]["sites"][0]["eventKey"] = json!(invalid);
        let text = markdown(&v);
        assert!(text.contains("[possible event; registration execution unverified]"));
        if !invalid.is_empty() {
            assert!(!text.contains(invalid));
        }
    }
}

#[test]
fn optional_witness_budget_drops_whole_section_before_ranked_source() {
    let store = archive(true);
    for (q, label) in [(FLOW_QUERY, FLOW_HEADING), (EVENT_QUERY, EVENT_PREFIX)] {
        let mut v = query(&store, q);
        // Model the documented earlier optional-group pruning stage, before
        // witness material competes with the remaining ranked source.
        let obj = v.as_object_mut().unwrap();
        obj.remove("blastRadius");
        obj.remove("dynamicSites");
        let grouped = groups(&v).unwrap();
        let projected = explore_view(&v, &grouped, true, true, false, false, false, true).unwrap();
        let full = markdown(&v);
        assert!(full.contains(label));
        assert!(projected.contains("**Source Code**"));
        assert!(!projected.contains(label));
        assert!(full.len() > projected.len());
        v["outputByteBudget"] = json!(projected.len());
        let rendered = markdown(&v);
        assert_eq!(
            rendered, projected,
            "drop the entire witness, not ranked source or an individual site"
        );
        assert!(
            rendered.contains("Bounded result: additional indexed evidence or source was omitted.")
        );
        assert!(rendered.len() <= v["outputByteBudget"].as_u64().unwrap() as usize);
    }
}

// The following witnesses begin with an actual indexed source graph and
// production Store query. JSON edits exercise refusal by the renderer only;
// none is passed off as an actual graph, compiler or test execution result.
const BLAST_QUERY: &str = "sharedProbe";
const BLAST_HEADING: &str = "**Blast radius (static locations; not runtime coverage)**";
const FOCAL_GROUP: &str = "- `sharedProbe` — 2 static caller site(s) (`src/focal.ts`)";
const QUIET_GROUP: &str = "- `sharedProbe` — 1 static caller site(s) (`src/quiet.ts`)";
const OMITTED: &str = "Some static caller evidence was omitted.";
const NO_ABSENCE: &str =
    "Static caller evidence is partial or qualification-limited; no absence claim.";
const NO_TEST_LINK: &str = "No test-like file links found within 3 admitted static caller hops.";

fn blast_archive(busy: bool) -> Store {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("src");
    fs::create_dir(&dir).unwrap();
    for (name, body) in [
        ("focal.ts", "export function sharedProbe() { return 71; }\n"),
        ("quiet.ts", "export function sharedProbe() { return 99; }\n"),
        ("one.test.ts", "import { sharedProbe } from './focal';\nexport function verifyDirect() { return sharedProbe(); }\n"),
        ("mid.ts", "import { sharedProbe } from './focal';\nexport function firstBridge() { return sharedProbe(); }\n"),
        ("two.test.ts", "import { firstBridge } from './mid';\nexport function verifySecond() { return firstBridge(); }\n"),
        ("outer.ts", "import { firstBridge } from './mid';\nexport function secondBridge() { return firstBridge(); }\n"),
        ("three.test.ts", "import { secondBridge } from './outer';\nexport function verifyThird() { return secondBridge(); }\n"),
        ("four.test.ts", "import { verifyThird } from './three.test';\nexport function verifyFourth() { return verifyThird(); }\n"),
        ("quiet-caller.ts", "import { sharedProbe } from './quiet';\nexport function quietReader() { return sharedProbe(); }\n"),
    ] {
        fs::write(dir.join(name), body).unwrap();
    }
    if busy {
        for i in 0..12 {
            fs::write(
                dir.join(format!("quiet-extra-{i}.ts")),
                format!("import {{ sharedProbe }} from './quiet';\nexport function extraReader{i}() {{ return sharedProbe(); }}\n"),
            ).unwrap();
        }
    }
    let mut store = Store::memory().unwrap();
    index(
        &mut store,
        t.path(),
        "r",
        &IndexOptions {
            store_source: true,
            ..Default::default()
        },
    )
    .unwrap();
    store
}

fn blast_group_at<'a>(v: &'a Value, path: &str) -> &'a Value {
    let matches: Vec<_> = v["blastRadius"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| g["file"] == path && g["name"] == BLAST_QUERY)
        .collect();
    assert_eq!(
        matches.len(),
        1,
        "missing unique indexed blast root: {path}: {v}"
    );
    matches[0]
}

fn blast_group_mut<'a>(v: &'a mut Value, path: &str) -> &'a mut Value {
    v["blastRadius"]["groups"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|g| g["file"] == path && g["name"] == BLAST_QUERY)
        .unwrap()
}

fn exact_indexed_site(snapshot: &cg_core::Snapshot, site: &Value) {
    let file = snapshot
        .files
        .iter()
        .find(|f| f.path == site["callerFile"].as_str().unwrap())
        .unwrap();
    let caller = file
        .nodes
        .iter()
        .find(|n| n.id == site["callerId"].as_str().unwrap())
        .unwrap();
    let callee = snapshot
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .find(|n| n.id == site["calleeId"].as_str().unwrap())
        .unwrap();
    assert_eq!(caller.name, site["callerName"].as_str().unwrap());
    let line = u32::try_from(site["line"].as_u64().unwrap()).unwrap();
    let col = u32::try_from(site["column"].as_u64().unwrap()).unwrap();
    let matching: Vec<_> = file
        .edges
        .iter()
        .filter(|e| {
            e.source == caller.id
                && e.target == callee.id
                && e.kind == "calls"
                && e.line == Some(line)
                && e.column == Some(col)
                && e.provenance == site["provenance"].as_str().unwrap()
        })
        .collect();
    assert_eq!(
        matching.len(),
        1,
        "not an exact persisted call occurrence: {site}"
    );
    assert!(caller.start_line <= line && line <= caller.end_line);
    // These authored TypeScript sites contain no escape or non-ASCII prefix.
    let source = file
        .source
        .as_ref()
        .unwrap()
        .lines()
        .nth(line as usize - 1)
        .unwrap();
    assert_eq!(
        source.get(col as usize..col as usize + callee.name.len()),
        Some(callee.name.as_str())
    );
}

#[test]
fn actual_blast_markdown_keeps_one_two_three_hops_and_distinct_homonyms() {
    let store = blast_archive(false);
    let v = query(&store, BLAST_QUERY);
    let snap = store.snapshot("r").unwrap().unwrap();
    assert_eq!(v["blastRadius"]["heuristicSitesQualified"], true);
    assert_eq!(v["blastRadius"]["truncated"], false);
    let focal = blast_group_at(&v, "src/focal.ts");
    let quiet = blast_group_at(&v, "src/quiet.ts");
    assert_ne!(focal["rootId"], quiet["rootId"]);
    assert_eq!(focal["incomplete"], false);
    assert_eq!(quiet["incomplete"], false);
    assert_eq!(quiet["testFileEvidence"], json!([]));
    let direct = focal["directCallSites"].as_array().unwrap();
    assert_eq!(direct.len(), 2);
    for site in direct
        .iter()
        .chain(quiet["directCallSites"].as_array().unwrap())
    {
        exact_indexed_site(&snap, site);
    }
    let tests = focal["testFileEvidence"].as_array().unwrap();
    assert_eq!(tests.len(), 3);
    let text = markdown(&v);
    assert!(
        text.contains(BLAST_HEADING) && text.contains(FOCAL_GROUP) && text.contains(QUIET_GROUP)
    );
    for (path, hops) in [
        ("src/one.test.ts", 1),
        ("src/two.test.ts", 2),
        ("src/three.test.ts", 3),
    ] {
        let t = tests.iter().find(|t| t["file"] == path).unwrap();
        assert_eq!(t["hops"], hops);
        let chain = t["calls"].as_array().unwrap();
        assert_eq!(chain.len(), hops);
        assert_eq!(chain[0]["callerFile"], path);
        assert_eq!(chain.last().unwrap()["calleeId"], focal["rootId"]);
        assert!(direct.contains(chain.last().unwrap()));
        for site in chain {
            exact_indexed_site(&snap, site);
        }
        assert!(chain
            .windows(2)
            .all(|s| s[0]["calleeId"] == s[1]["callerId"]));
        let first = &chain[0];
        assert!(text.contains(&format!("Reported test-like path `{path}`:{}:{} [{}] ({hops} static caller hop(s); execution unverified)",
            first["line"], first["column"], first["provenance"].as_str().unwrap())));
    }
    assert!(!text.contains("Reported test-like path `src/four.test.ts`"));
    assert!(text.contains(NO_TEST_LINK));
    assert!(text.contains("return 71;") && text.contains("return 99;"));
    assert_eq!(
        query(&store, BLAST_QUERY),
        v,
        "Markdown cannot rewrite typed evidence"
    );
}

#[test]
fn actual_blast_payload_damage_omits_only_the_invalid_group() {
    let store = blast_archive(false);
    let original = query(&store, BLAST_QUERY);
    assert!(markdown(&original).contains(FOCAL_GROUP));
    assert!(markdown(&original).contains(QUIET_GROUP));
    for variant in [
        "zero-hops",
        "four-hops",
        "inconsistent-hops",
        "conflicting-provenance",
        "duplicate-test-path",
        "zero-line",
        "missing-column",
        "oversized-column",
        "unknown-provenance",
        "unmatched-direct-site",
    ] {
        let mut v = original.clone();
        let g = blast_group_mut(&mut v, "src/focal.ts");
        match variant {
            "zero-hops" => g["testFileEvidence"][0]["hops"] = json!(0),
            "four-hops" => g["testFileEvidence"][0]["hops"] = json!(4),
            "inconsistent-hops" => g["testFileEvidence"][0]["hops"] = json!(3),
            "conflicting-provenance" => {
                let mut duplicate = g["directCallSites"][0].clone();
                duplicate["provenance"] = json!("tree-sitter");
                g["directCallSites"].as_array_mut().unwrap().push(duplicate);
            }
            "duplicate-test-path" => {
                let duplicate = g["testFileEvidence"][0].clone();
                g["testFileEvidence"]
                    .as_array_mut()
                    .unwrap()
                    .push(duplicate);
            }
            "zero-line" => g["directCallSites"][0]["line"] = json!(0),
            "missing-column" => {
                g["directCallSites"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove("column");
            }
            "oversized-column" => {
                g["directCallSites"][0]["column"] = json!(u64::from(u32::MAX) + 1)
            }
            "unknown-provenance" => {
                g["directCallSites"][0]["provenance"] = json!("unknown-publisher")
            }
            "unmatched-direct-site" => {
                let calls = g["testFileEvidence"][0]["calls"].as_array_mut().unwrap();
                calls.last_mut().unwrap()["provenance"] = json!("tree-sitter");
            }
            _ => unreachable!(),
        }
        let before = v.clone();
        let text = markdown(&v);
        assert_eq!(
            v, before,
            "renderer altered negative display input: {variant}"
        );
        assert!(
            !text.contains(FOCAL_GROUP)
                && !text.contains("Reported test-like path `src/one.test.ts`"),
            "{variant}: {text}"
        );
        assert!(
            text.contains(QUIET_GROUP) && text.contains(OMITTED),
            "{variant}: {text}"
        );
        assert!(
            text.contains(NO_TEST_LINK)
                && text.contains("return 71;")
                && text.contains("return 99;"),
            "{variant}: {text}"
        );
    }
    let mut v = original.clone();
    let duplicate = blast_group_at(&v, "src/focal.ts").clone();
    v["blastRadius"]["groups"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    let text = markdown(&v);
    assert!(!text.contains(FOCAL_GROUP) && text.contains(QUIET_GROUP) && text.contains(OMITTED));

    // Both actual source-resolved groups are heuristic. A display-only
    // unqualified header must withhold both rather than invent direct sites.
    let mut unqualified = original.clone();
    unqualified["blastRadius"]["heuristicSitesQualified"] = json!(false);
    let text = markdown(&unqualified);
    assert!(!text.contains(FOCAL_GROUP) && !text.contains(QUIET_GROUP));
    assert!(text.contains(OMITTED) && !text.contains(NO_TEST_LINK));
    assert!(text.contains("return 71;") && text.contains("return 99;"));
    assert_eq!(query(&store, BLAST_QUERY), original);
}

#[test]
fn actual_blast_query_truncation_and_render_budget_preserve_ranked_source() {
    let store = blast_archive(true);
    let mut v = query(&store, BLAST_QUERY);
    assert_eq!(v["blastRadius"]["truncated"], true);
    let quiet = blast_group_at(&v, "src/quiet.ts");
    assert_eq!(quiet["incomplete"], true);
    assert_eq!(quiet["directCallSites"].as_array().unwrap().len(), 12);
    let complete = markdown(&v);
    assert!(
        complete.contains(FOCAL_GROUP)
            && complete.contains("12 static caller site(s) (`src/quiet.ts`)")
    );
    assert!(
        complete.contains(NO_ABSENCE)
            && complete.contains(OMITTED)
            && !complete.contains(NO_TEST_LINK)
    );
    let grouped = groups(&v).unwrap();
    let projected = explore_view(&v, &grouped, true, true, false, false, false, true).unwrap();
    assert!(projected.contains("return 71;") && projected.contains("return 99;"));
    assert!(complete.len() > projected.len());
    v["outputByteBudget"] = json!(projected.len());
    let bounded = markdown(&v);
    assert_eq!(
        bounded, projected,
        "prune the optional blast section, not individual source rows"
    );
    assert!(!bounded.contains(BLAST_HEADING) && bounded.contains("Bounded result:"));
    assert_eq!(query(&store, BLAST_QUERY)["blastRadius"], v["blastRadius"]);
}

#[test]
fn actual_scip_relationships_are_not_promoted_to_materialized_blast_sites() {
    use sha2::{Digest, Sha256};
    // Checked-in actual Sourcegraph scip-go producer artifact; not synthetic
    // compiler rows and no compiler/application execution by this test.
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../indexer/tests/fixtures/go-compiler");
    let bytes = fs::read(fixture.join("graph.scip")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        "abff5f7c2b2a8afa3d712e4c264f347ea3d5a9289bd6af9a80ecbec5bba4bee4"
    );
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("src");
    fs::create_dir(&root).unwrap();
    for name in ["calls.go", "go.mod"] {
        fs::copy(fixture.join(name), root.join(name)).unwrap();
    }
    let artifact = t.path().join("graph.scip");
    fs::write(&artifact, bytes).unwrap();
    let mut store = Store::memory().unwrap();
    let result = index(
        &mut store,
        &root,
        "r",
        &IndexOptions {
            scip: vec![artifact],
            store_source: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(result.scip.covered_files, 1);
    let actual = store
        .query(Some("r"), "callers", &json!({"symbol":"Scalar"}))
        .unwrap();
    let nodes: std::collections::BTreeMap<_, _> = actual["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| (n["id"].as_str().unwrap(), n))
        .collect();
    let mut sites: Vec<_> = actual["edges"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "calls")
        .map(|e| {
            assert_eq!(e["provenance"], "scip");
            (
                nodes[e["from"]["id"].as_str().unwrap()]["name"].as_str().unwrap(),
                e["line"].as_u64().unwrap(),
                e["column"].as_u64().unwrap(),
            )
        })
        .collect();
    sites.sort_unstable();
    assert_eq!(sites, [("Commented", 14, 42), ("Wrapped", 15, 43)]);
    // The current blast collector intentionally enumerates materialized call
    // edges, not reconstructed SCIP references from the traversal API.
    let snap = store.snapshot("r").unwrap().unwrap();
    let target = actual["root"]["id"].as_str().unwrap();
    assert!(!snap.files.iter().flat_map(|f| &f.edges).any(|e| {
        e.target == target && e.kind == "calls"
    }));
    let v = query(&store, "Scalar");
    assert_eq!(v["blastRadius"]["groups"], json!([]));
    let positive = markdown(&v);
    assert!(positive.contains("**Relationships**") && positive.contains("[calls; scip]"));
    assert!(positive.contains("func Scalar") && !positive.contains(BLAST_HEADING));
    // Qualification flag affects only displayed blast witnesses; actual
    // relationship occurrences and retained source must not disappear.
    let mut unqualified = v.clone();
    unqualified["blastRadius"]["heuristicSitesQualified"] = json!(false);
    let text = markdown(&unqualified);
    assert!(text.contains("**Relationships**") && text.contains("[calls; scip]"));
    assert!(text.contains("func Scalar") && !text.contains(BLAST_HEADING));
    assert!(!text.contains(NO_TEST_LINK));
    assert_eq!(query(&store, "Scalar"), v);
    assert_eq!(store.query(Some("r"), "callers", &json!({"symbol":"Scalar"})).unwrap(), actual);
}
