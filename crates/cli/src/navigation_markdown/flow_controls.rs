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
