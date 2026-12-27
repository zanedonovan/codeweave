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
fn actual_interface_family_markdown_is_bounded_static_declaration_evidence() {
    use std::fmt::Write as _;
    // The existing indexer interface_family_explore fixture and original
    // dynamic-boundaries.test.ts family shape, with no source retention.
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("engine.ts"), "import { registry } from './registry';\nexport class WorkflowExecute {\n  processRunExecutionData() { return this.runNode(); }\n  runNode() { return this.executeNode(); }\n  executeNode() {\n    const nodeType = registry.get('http');\n    return nodeType.execute();\n  }\n}").unwrap();
    fs::write(src.join("registry.ts"), "import type { INodeType } from './nodes';\nclass Registry {\n  private m: Record<string, INodeType> = {};\n  get(k: string): INodeType { return this.m[k]!; }\n}\nexport const registry = new Registry();").unwrap();
    fs::write(dir.path().join("spannercg.json"), r#"{"include":["**/*.ts"],"exclude":[]}"#).unwrap();
    let mut store = Store::memory().unwrap();
    for count in [9usize, 3] {
        let mut source = String::from("export interface INodeType { execute(): unknown; }");
        for (i, name) in ["Http", "Set", "If", "Merge", "Code", "Webhook", "Cron", "Func", "NoOp"]
            .iter().take(count).enumerate()
        {
            write!(source, "\nexport class {name}Node implements INodeType {{ execute() {{ return {i}; }} }}").unwrap();
        }
        fs::write(src.join("nodes.ts"), source).unwrap();
        index(&mut store, dir.path(), "r", &IndexOptions {
            store_source: false, ..Default::default()
        }).unwrap();
        let value = query(&store, "processRunExecutionData executeNode execute");
        let text = markdown(&value);
        const HEADING: &str = "**Interface dispatch (indexed declaration family; runtime unverified)**";
        if count == 3 {
            assert!(value.get("interfaceFamily").is_none());
            assert!(!text.contains(HEADING));
            continue;
        }
        let hint = &value["interfaceFamily"];
        assert_eq!(hint["declaredClassCount"], 9);
        let mut baseline = value.clone();
        baseline.as_object_mut().unwrap().remove("interfaceFamily");
        let prior = markdown(&baseline);
        let family = text.split_once(HEADING).unwrap().1;
        assert!(family.contains("`execute` — **9**") && family.contains("`INodeType`"));
        assert!(family.contains("not resolved call targets or signature compatibility"));
        assert!(family.contains("`HttpNode::execute` (`src/nodes.ts`:2)"));
        assert!(family.contains("Further indexed members omitted"));
        assert!(!text.contains("**Source Code**"));
        let selected = groups(&value).unwrap();
        let visible: Vec<_> = selected.iter().flatten().copied().collect();
        let section = interface_family_hint(&value, &visible).unwrap();
        assert_eq!(text.replace(&section, ""), prior);

        let mut tight = value.clone();
        tight["outputByteBudget"] = json!(prior.len());
        assert_eq!(markdown(&tight), prior, "optional hint cannot displace prior output");
        let visible: Vec<_> = visible.into_iter().filter(|n| n["filePath"] != "src/nodes.ts").collect();
        assert!(interface_family_hint(&value, &visible).is_none());
        for (field, invalid) in [("runtimeVerified", json!(true)), ("repo", json!("foreign")),
            ("revision", json!("stale")), ("declaredClassCount", json!(8))]
        {
            let mut bad = value.clone();
            bad["interfaceFamily"][field] = invalid;
            assert_eq!(markdown(&bad), prior, "{field}");
        }
        let mut bad = value.clone();
        bad["interfaceFamily"]["samples"][0]["id"] = json!("foreign-member");
        assert_eq!(markdown(&bad), prior);
        assert_eq!(query(&store, "processRunExecutionData executeNode execute"), value);
    }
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

const DYNAMIC_HEADING: &str = "**Dynamic boundaries (indexed syntax; not resolved targets)**";
struct DynamicCase {
    path: &'static str,
    language: &'static str,
    prefix: &'static str,
    body: &'static str,
    suffix: &'static str,
    owner: &'static str,
    peer: &'static str,
    marker: &'static str,
    form: &'static str,
    label: &'static str,
    key: Option<&'static str>,
    basis: Option<&'static str>,
    more: u32,
    negative_from: &'static str,
    negative_to: &'static str,
}
fn dynamic_publish(store: &mut Store, dir: &std::path::Path, retained: bool) -> bool {
    index(
        store,
        dir,
        "r",
        &IndexOptions {
            store_source: retained,
            ..Default::default()
        },
    )
    .unwrap()
    .published
}
fn dynamic_section(text: &str) -> &str {
    text.split_once(DYNAMIC_HEADING)
        .unwrap()
        .1
        .split("\n**")
        .next()
        .unwrap()
}
fn physical_site(source: &str, marker: &str) -> (u32, u32) {
    let (row, col) = source
        .lines()
        .enumerate()
        .find_map(|(i, line)| {
            line.find(marker)
                .map(|pos| (i + 1, line[..pos].encode_utf16().count()))
        })
        .expect("fixture marker");
    (row.try_into().unwrap(), col.try_into().unwrap())
}
#[test]
fn actual_multilingual_dynamic_boundaries_preserve_syntax_and_retained_authority() {
    let cases = [
        DynamicCase {
            path: "router.ts", language: "typescript",
            prefix: "const table: Record<string, (x: number) => void> = {};\nconst preface = \"🍏\"; ",
            body: "export function routeSave(x: number) { const icon = \"🍏\"; table['save'](x); }",
            suffix: "\nexport function onSave(x: number) { return x; }\n",
            owner: "routeSave", peer: "onSave", marker: "table['save']", form: "computed-call", label: "computed member call",
            key: Some("save"), basis: Some("literal spelling"), more: 0,
            negative_from: "table['save'](x)", negative_to: "table['save']",
        },
        DynamicCase {
            path: "router.js", language: "javascript",
            prefix: "const emitter = { emit(name,data) {} };\n",
            body: "function routeAny(name,data) { return emitter.emit(name,data); }",
            suffix: "\nfunction onSave(data) { return data; }\n",
            owner: "routeAny", peer: "onSave", marker: "emitter.emit(name,data)", form: "var-key-dispatch", label: "variable-key dispatch syntax",
            key: None, basis: None, more: 0,
            negative_from: "emitter.emit(name,data)", negative_to: "emitter.emit('save',data)",
        },
        DynamicCase {
            path: "router.py", language: "python", prefix: "",
            body: "def routePython(obj, value):\n    return getattr(obj, 'handle_save')(value)",
            suffix: "\n\ndef handle_save(value):\n    return value\n",
            owner: "routePython", peer: "handle_save", marker: "getattr(obj", form: "getattr-call", label: "getattr syntax",
            key: Some("handle_save"), basis: Some("literal spelling"), more: 0,
            negative_from: "getattr(obj, 'handle_save')(value)", negative_to: "getattr(obj, 'handle_save')",
        },
        DynamicCase {
            path: "router.py", language: "python", prefix: "",
            body: "def routePrefix(obj, kind):\n    handler = getattr(obj, 'handle_' + kind)\n    return handler()",
            suffix: "\n\ndef handle_save():\n    return 0\n",
            owner: "routePrefix", peer: "handle_save", marker: "handler = getattr", form: "getattr-assign", label: "getattr syntax",
            key: Some("handle_"), basis: Some("literal prefix"), more: 0,
            negative_from: "return handler()", negative_to: "return handler",
        },
        DynamicCase {
            path: "router.rb", language: "ruby", prefix: "",
            body: "def routeRuby(target)\n  target.send(:handle_save, 1)\n  target.public_send('handle_save', 2)\nend",
            suffix: "\n\ndef handle_save(value)\n  value\nend\n",
            owner: "routeRuby", peer: "handle_save", marker: "target.send", form: "ruby-send", label: "Ruby send syntax",
            key: Some("handle_save"), basis: Some("literal spelling"), more: 1,
            negative_from: "target.send(:handle_save, 1)\n  target.public_send('handle_save', 2)", negative_to: "target.method(:handle_save)\n  target.method('handle_save')",
        },
        DynamicCase {
            path: "Router.java", language: "java", prefix: "public class Router {\n  ",
            body: "public void routeJava(Object o) throws ReflectiveOperationException {\n    o.getClass().getMethod(\"handlePing\").invoke(o);\n  }",
            suffix: "\n  public void handlePing() {}\n}\n",
            owner: "routeJava", peer: "handlePing", marker: "o.getClass().getMethod", form: "reflection", label: "reflection syntax",
            key: Some("handlePing"), basis: Some("literal spelling"), more: 0,
            negative_from: ".getMethod(\"handlePing\").invoke(o)", negative_to: ".getMethod(\"handlePing\")",
        },
        DynamicCase {
            path: "Router.cs", language: "csharp",
            prefix: "public class CreateCmd {}\npublic class CreateTodoItemCommand { public CreateTodoItemCommand(CreateCmd c) {} }\npublic class Bus { public int Send(CreateTodoItemCommand c) { return 0; } }\npublic class Router {\n  private readonly Bus _mediator = new Bus();\n  ",
            body: "public int routeCs(CreateCmd c) {\n    return _mediator.Send(new CreateTodoItemCommand(c));\n  }",
            suffix: "\n  public int HandleCreateTodoItemCommand() { return 0; }\n}\n",
            owner: "routeCs", peer: "HandleCreateTodoItemCommand", marker: "_mediator.Send", form: "typed-bus", label: "typed bus syntax",
            key: Some("CreateTodoItemCommand"), basis: Some("type spelling"), more: 0,
            negative_from: "return _mediator.Send(new CreateTodoItemCommand(c));", negative_to: "var command = new CreateTodoItemCommand(c); return _mediator.Send(command);",
        },
    ];
    for c in cases {
        let source = format!("{}{}{}", c.prefix, c.body, c.suffix);
        let start = c.prefix.bytes().filter(|b| *b == b'\n').count() as u32 + 1;
        let (line, column) = physical_site(&source, c.marker);
        let standalone = cg_core::dynamic_sites::scan(c.language, c.body, start);
        assert_eq!(standalone.len(), 1, "{} scanner baseline", c.owner);
        let h = &standalone[0];
        assert_eq!(
            (h.form, h.key.as_deref(), h.key_basis, h.more_sites),
            (c.form, c.key, c.basis, c.more),
            "{} scanner baseline",
            c.owner
        );
        let off = if line == start {
            c.prefix.rsplit('\n').next().unwrap().encode_utf16().count() as u32
        } else {
            0
        };
        assert_eq!(
            (h.line, h.column + off),
            (line, column),
            "{} scanner coordinates",
            c.owner
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(c.path);
        fs::write(&path, &source).unwrap();
        let mut store = Store::memory().unwrap();
        assert!(dynamic_publish(&mut store, dir.path(), true));
        let baseline = store.snapshot("r").unwrap().unwrap();
        let q = format!("{} {}", c.owner, c.peer);
        let view = query(&store, &q);
        let sites = view["dynamicSites"].as_array().unwrap_or_else(|| {
            panic!(
                "{} actual Explore missing dynamic syntax after green scanner: {view}",
                c.owner
            )
        });
        assert_eq!(sites.len(), 1, "{} actual Explore", c.owner);
        let site = &sites[0];
        let owner = named(&view, &site["ownerId"]);
        assert_eq!(owner["name"], c.owner);
        assert_eq!(site["filePath"], c.path);
        assert_eq!(site["line"], line);
        assert_eq!(site["column"], column);
        assert_eq!(site["form"], c.form);
        assert_eq!(site["moreSites"], c.more);
        assert_eq!(site["evidence"], "source syntax only; not a call edge");
        if let (Some(key), Some(basis)) = (c.key, c.basis) {
            assert_eq!(site["key"], key);
            assert_eq!(site["keyBasis"], basis);
            let peers = site["lexicalSuggestions"].as_array().unwrap();
            assert_eq!(peers.len(), 1);
            assert_eq!(peers[0]["name"], c.peer);
            assert_eq!(peers[0]["basis"], "named in query; lexical match only");
            assert_eq!(named(&view, &peers[0]["id"])["name"], c.peer);
            // The producer reply is genuine; only these display copies are
            // malformed. Keep the qualified site while withholding its peer.
            for field in ["filePath", "name", "basis", "id", "duplicate"] {
                let mut forged = view.clone();
                let suggestion = &mut forged["dynamicSites"][0]["lexicalSuggestions"];
                match field {
                    "filePath" => suggestion[0]["filePath"] = json!("foreign/path"),
                    "name" => suggestion[0]["name"] = json!("incorrectPeer"),
                    "basis" => suggestion[0]["basis"] = json!("resolved target"),
                    "id" => suggestion[0]["id"] = site["ownerId"].clone(),
                    "duplicate" => {
                        let dupe = suggestion[0].clone();
                        suggestion.as_array_mut().unwrap().push(dupe);
                    }
                    _ => unreachable!(),
                }
                let display = markdown(&forged);
                let section = dynamic_section(&display);
                assert!(section.contains(c.owner) && section.contains(c.label));
                assert!(
                    !section.contains("Named lexical match:"),
                    "{} {field}: {section}",
                    c.owner
                );
            }
        } else {
            assert!(
                site.get("key").is_none()
                    && site.get("keyBasis").is_none()
                    && site.get("lexicalSuggestions").is_none()
            );
        }
        let section = dynamic_section(&markdown(&view)).to_owned();
        assert!(
            section.contains(c.owner)
                && section.contains(c.label)
                && section.contains(&format!("{}:{line}:{column}", c.path)),
            "{} Markdown: {section}",
            c.owner
        );
        assert_eq!(section.contains("not a resolved target."), c.key.is_some());
        assert_eq!(
            section.contains("further matching syntax site(s)"),
            c.more != 0
        );
        let calls = store
            .query(
                Some("r"),
                "callees",
                &json!({"symbol":owner["id"].as_str().unwrap()}),
            )
            .unwrap();
        assert!(
            !calls["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|n| n["name"] == c.peer),
            "lexical peer must not be a resolved callee"
        );
        assert_eq!(
            store.snapshot("r").unwrap().unwrap(),
            baseline,
            "query/render must not publish"
        );
        assert!(!dynamic_publish(&mut store, dir.path(), true));
        assert!(dynamic_publish(&mut store, dir.path(), false));
        let revoked = query(&store, &q);
        assert!(
            revoked.get("dynamicSites").is_none() && !markdown(&revoked).contains(DYNAMIC_HEADING),
            "{} retained-source revocation",
            c.owner
        );
        assert!(dynamic_publish(&mut store, dir.path(), true));
        assert_eq!(store.snapshot("r").unwrap().unwrap(), baseline);
        assert_eq!(query(&store, &q), view);
        assert_eq!(c.body.matches(c.negative_from).count(), 1);
        let negative_body = c.body.replace(c.negative_from, c.negative_to);
        assert!(
            cg_core::dynamic_sites::scan(c.language, &negative_body, start).is_empty(),
            "{} unqualified scanner shape",
            c.owner
        );
        fs::write(&path, format!("{}{}{}", c.prefix, negative_body, c.suffix)).unwrap();
        assert!(dynamic_publish(&mut store, dir.path(), true));
        let negative = query(&store, &q);
        assert!(
            negative.get("dynamicSites").is_none()
                && !markdown(&negative).contains(DYNAMIC_HEADING),
            "{} unqualified indexed shape",
            c.owner
        );
        let mut fresh = Store::memory().unwrap();
        assert!(dynamic_publish(&mut fresh, dir.path(), true));
        assert_eq!(fresh.snapshot("r").unwrap(), store.snapshot("r").unwrap());
        fs::write(&path, &source).unwrap();
        assert!(dynamic_publish(&mut store, dir.path(), true));
        assert_eq!(store.snapshot("r").unwrap().unwrap(), baseline);
        assert_eq!(query(&store, &q), view);
        assert!(!dynamic_publish(&mut store, dir.path(), true));
    }
}

#[test]
fn actual_dynamic_boundary_caps_and_graph_authority_withhold_only_syntax() {
    const SOURCE: &str = "declare const table: Record<string, () => void>;\nexport function capAlpha(k: string) { table['alpha'](); table['alpha'](); table['beta'](); table[k](); table['delta'](); }\nexport function capBeta(k: string) { table['first'](); table['second'](); table[k](); table['last'](); }\n";
    const Q: &str = "capAlpha capBeta";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("caps.ts");
    fs::write(&path, SOURCE).unwrap();
    let mut store = Store::memory().unwrap();
    assert!(dynamic_publish(&mut store, dir.path(), true));
    let baseline = store.snapshot("r").unwrap().unwrap();
    let view = query(&store, Q);
    let sites = view["dynamicSites"].as_array().expect("actual cap query");
    assert_eq!(sites.len(), 4);
    let observed: Vec<_> = sites
        .iter()
        .map(|s| {
            (
                named(&view, &s["ownerId"])["name"].as_str().unwrap(),
                s["key"].as_str(),
                s["moreSites"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        observed,
        [
            ("capAlpha", Some("alpha"), 1),
            ("capAlpha", Some("beta"), 0),
            ("capAlpha", None, 0),
            ("capBeta", Some("first"), 0)
        ]
    );
    let section = dynamic_section(&markdown(&view)).to_owned();
    assert_eq!(section.lines().filter(|l| l.starts_with("- ")).count(), 4);
    assert!(
        section.contains("1 further matching syntax site(s)")
            && section.contains("not a resolved target.")
    );
    // Malformed display comes only from a clone of actual typed evidence.
    let mut forged = view.clone();
    let alpha = sites[0]["ownerId"].clone();
    let row = forged["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|n| n["repo"] == "r" && n["id"] == alpha)
        .unwrap();
    row["code"]["origin"] = json!("liveCheckout");
    let section = dynamic_section(&markdown(&forged)).to_owned();
    assert_eq!(section.lines().filter(|l| l.starts_with("- ")).count(), 1);
    assert!(section.contains("capBeta") && !section.contains("- `capAlpha`"));
    for q in ["capAlpha", "capAlpha capAlpha", "capAlpha capBeta extra"] {
        assert!(query(&store, q).get("dynamicSites").is_none(), "{q}");
    }
    fs::write(
        dir.path().join("dupe.ts"),
        "export function capBeta(k: string) {}\n",
    )
    .unwrap();
    assert!(dynamic_publish(&mut store, dir.path(), true));
    let duplicate = query(&store, Q);
    assert!(
        duplicate.get("dynamicSites").is_none() && !markdown(&duplicate).contains(DYNAMIC_HEADING)
    );
    fs::remove_file(dir.path().join("dupe.ts")).unwrap();
    assert!(dynamic_publish(&mut store, dir.path(), true));
    assert_eq!(query(&store, Q), view);
    let connected = SOURCE.replace(
        "table['delta'](); }",
        "table['delta'](); return capBeta(k); }",
    );
    assert_ne!(connected, SOURCE);
    fs::write(&path, &connected).unwrap();
    assert!(dynamic_publish(&mut store, dir.path(), true));
    let calls = store
        .query(Some("r"), "callees", &json!({"symbol":"capAlpha"}))
        .unwrap();
    assert!(
        calls["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["name"] == "capBeta"),
        "actual static connection control"
    );
    let connected_view = query(&store, Q);
    assert!(
        connected_view.get("dynamicSites").is_none()
            && !markdown(&connected_view).contains(DYNAMIC_HEADING)
    );
    fs::write(&path, SOURCE).unwrap();
    assert!(dynamic_publish(&mut store, dir.path(), true));
    assert_eq!(store.snapshot("r").unwrap().unwrap(), baseline);
    assert_eq!(query(&store, Q), view);
    let clipped = format!("declare const table: Record<string, () => void>;\nexport function clipped(k: string) {{\n{}  table['beta']();\n}}\n", "// owned padding\n".repeat(400));
    fs::write(dir.path().join("clipped.ts"), &clipped).unwrap();
    assert!(dynamic_publish(&mut store, dir.path(), true));
    let clipped_view = query(&store, "clipped capBeta");
    let clipped_node = clipped_view["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == "clipped")
        .expect("actual clipped symbol visible");
    let code = &clipped_node["code"];
    assert!(
        code["available"] != true
            || code["byteTruncated"] != false
            || code["startLine"] != clipped_node["startLine"]
            || code["endLine"] != clipped_node["endLine"],
        "actual body must be incomplete"
    );
    // capBeta itself has genuine dynamic syntax; only the clipped owner's body
    // is withheld. No hint may cross retained source clipping.
    let beta_node = clipped_view["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == "capBeta")
        .expect("unaffected owner visible");
    let beta_code = &beta_node["code"];
    assert_eq!(beta_code["available"], true);
    assert_eq!(beta_code["byteTruncated"], false);
    assert_eq!(beta_code["startLine"], beta_node["startLine"]);
    assert_eq!(beta_code["endLine"], beta_node["endLine"]);
    let sites = clipped_view["dynamicSites"]
        .as_array()
        .expect("unaffected owner retains syntax");
    assert_eq!(sites.len(), 3);
    assert!(sites
        .iter()
        .all(|s| named(&clipped_view, &s["ownerId"])["name"] == "capBeta"));
    let clipped_display = markdown(&clipped_view);
    let clipped_section = dynamic_section(&clipped_display);
    assert_eq!(
        clipped_section
            .lines()
            .filter(|l| l.starts_with("- "))
            .count(),
        3
    );
    assert!(!clipped_section.contains("- `clipped`"));
    fs::remove_file(dir.path().join("clipped.ts")).unwrap();
    assert!(dynamic_publish(&mut store, dir.path(), true));
    let foreign = tempfile::tempdir().unwrap();
    fs::write(
        foreign.path().join("peer.ts"),
        "export function foreignBeta() {}\n",
    )
    .unwrap();
    index(
        &mut store,
        foreign.path(),
        "s",
        &IndexOptions {
            store_source: true,
            ..Default::default()
        },
    )
    .unwrap();
    let foreign_view = query(&store, "capAlpha foreignBeta");
    let foreign_sites = foreign_view["dynamicSites"]
        .as_array()
        .expect("own syntax survives foreign peer");
    assert_eq!(foreign_sites.len(), 3);
    assert!(foreign_sites
        .iter()
        .all(|s| s["repo"] == "r" && s.get("lexicalSuggestions").is_none()));
    assert_eq!(store.snapshot("r").unwrap().unwrap(), baseline);
    assert!(!dynamic_publish(&mut store, dir.path(), true));
}
