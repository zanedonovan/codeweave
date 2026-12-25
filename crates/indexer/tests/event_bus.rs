use cg_core::{Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use serde_json::json;
use std::{fs, path::Path};

const BUS:&str="type Handler = (p: unknown) => void;\nexport class EventBus {\n  private listeners: Record<string, Handler[]> = {};\n  on(event: string, fn: Handler) { (this.listeners[event] ??= []).push(fn); }\n  emit(event: string, payload: unknown) { for (const fn of this.listeners[event] ?? []) fn(payload); }\n}\nexport const bus = new EventBus();";
const BILLING:&str="import { bus } from './bus';\nexport function settleInvoice(payload: unknown) { return payload; }\nbus.on('invoice.settled', settleInvoice);";
const CHECKOUT:&str="import { bus } from './bus';\nexport function completeCheckout(order: unknown) {\n  bus.emit('invoice.settled', order);\n}";
fn put(root: &Path, path: &str, body: &str) {
    fs::write(root.join(path), body).unwrap();
}
fn seed(root: &Path) {
    for (p, s) in [
        ("bus.ts", BUS),
        ("billing.ts", BILLING),
        ("checkout.ts", CHECKOUT),
    ] {
        put(root, p, s);
    }
}
fn publish(root: &Path, db: &mut Store, retained: bool) -> Snapshot {
    index(
        db,
        root,
        "r",
        &IndexOptions {
            store_source: retained,
            ..Default::default()
        },
    )
    .unwrap();
    db.snapshot("r").unwrap().unwrap()
}
fn events(s: &Snapshot) -> Vec<&cg_core::Edge> {
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["synthesizedBy"] == "ts-singleton-event")
        .collect()
}
fn evidence(db: &Store) -> serde_json::Value {
    db.query(
        Some("r"),
        "explore",
        &json!({"query":"completeCheckout settleInvoice"}),
    )
    .unwrap()["eventDispatch"]
        .clone()
}
#[test]
fn actual_literal_singleton_edge_refreshes_and_respects_source_retention() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    seed(p);
    put(
        p,
        "billing.ts",
        &BILLING.replace("bus.on('invoice.settled', settleInvoice);", ""),
    );
    let mut db = Store::memory().unwrap();
    assert!(events(&publish(p, &mut db, false)).is_empty());
    put(p, "billing.ts", BILLING);
    let warm = publish(p, &mut db, false);
    let rows = events(&warm);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].kind, "possible_event_callback");
    assert_eq!(rows[0].metadata["registrationExecutionVerified"], false);
    assert!(rows[0].metadata.get("eventKey").is_none());
    assert_eq!(rows[0].line, Some(3));
    assert_eq!(rows[0].metadata["registrationLine"], 3);
    let mut fresh = Store::memory().unwrap();
    assert_eq!(warm, publish(p, &mut fresh, false));
    let view = evidence(&db);
    assert_eq!(view["kind"], "possible_event_callback");
    assert_eq!(view["registrationExecutionVerified"], false);
    assert!(view["sites"][0].get("eventKey").is_none());
    let retained = publish(p, &mut db, true);
    assert_eq!(events(&retained)[0].metadata["eventKey"], "invoice.settled");
    assert_eq!(evidence(&db)["sites"][0]["eventKey"], "invoice.settled");
    let revoked = publish(p, &mut db, false);
    assert!(events(&revoked)[0].metadata.get("eventKey").is_none());
    assert!(evidence(&db)["sites"][0].get("eventKey").is_none());
    put(
        p,
        "billing.ts",
        &BILLING.replace("bus.on('invoice.settled', settleInvoice);", ""),
    );
    assert!(events(&publish(p, &mut db, false)).is_empty());
    assert!(evidence(&db).is_null());
    let mut fresh = Store::memory().unwrap();
    assert_eq!(publish(p, &mut db, false), publish(p, &mut fresh, false));
}
#[test]
fn refuses_prototype_keys_other_instances_shadow_wrong_import_and_unsupported_registry() {
    let controls = [
        ("bus.ts", BUS.replace(".push(fn)", ".unshift(fn)")),
        (
            "bus.ts",
            BUS.replace(
                "export class EventBus {",
                "export class EventBus extends Other {",
            ),
        ),
        (
            "billing.ts",
            BILLING.replace("import { bus }", "import type { bus }"),
        ),
        (
            "billing.ts",
            format!("{BILLING}\nexport const escaped=bus;"),
        ),
        (
            "billing.ts",
            format!("{BILLING}\nbus.on('invoice.settled', settleInvoice);"),
        ),
        (
            "checkout.ts",
            CHECKOUT.replace("order: unknown", "order: unknown, bus: EventBus"),
        ),
        ("checkout.ts", CHECKOUT.replace("bus.emit(", "bus.emit?.(")),
        (
            "checkout.ts",
            CHECKOUT.replace("'invoice.settled'", "eventName"),
        ),
        (
            "checkout.ts",
            CHECKOUT.replace("'invoice.settled'", "'constructor'"),
        ),
        ("checkout.ts", CHECKOUT.replace("./bus", "./other")),
    ];
    for (path, changed) in controls {
        let t = tempfile::tempdir().unwrap();
        seed(t.path());
        put(t.path(), "other.ts", BUS);
        put(t.path(), path, &changed);
        let mut db = Store::memory().unwrap();
        assert!(
            events(&publish(t.path(), &mut db, false)).is_empty(),
            "{path}: {changed}"
        );
    }
    for third in [
        "import * as p from './bus'; p.bus.emit = () => {};",
        "export {bus} from './bus';",
    ] {
        let t = tempfile::tempdir().unwrap();
        seed(t.path());
        put(t.path(), "third.ts", third);
        assert!(
            events(&publish(t.path(), &mut Store::memory().unwrap(), false)).is_empty(),
            "{third}"
        );
    }
    // A genuinely malformed file refuses publication before this bridge; old
    // revision evidence remains intact rather than appearing as a new graph.
    let t = tempfile::tempdir().unwrap();
    seed(t.path());
    let mut db = Store::memory().unwrap();
    let before = publish(t.path(), &mut db, false);
    put(
        t.path(),
        "third.ts",
        "import {bus} from './bus'; bus.emit = (",
    );
    assert_eq!(events(&before).len(), 1);
    let error = index(&mut db, t.path(), "r", &Default::default()).unwrap_err();
    assert!(format!("{error:#}").contains("parse tree contains syntax errors"));
    assert_eq!(db.snapshot("r").unwrap().unwrap(), before);
    let t = tempfile::tempdir().unwrap();
    seed(t.path());
    put(t.path(), "bus.js", "export const bus = {};");
    assert!(events(&publish(t.path(), &mut Store::memory().unwrap(), false)).is_empty());
}
#[test]
fn qualified_aliases_safe_keys_and_scip_source_authority() {
    let t = tempfile::tempdir().unwrap();
    seed(t.path());
    put(
        t.path(),
        "billing.ts",
        &BILLING
            .replace("{ bus }", "{ bus as notifier }")
            .replace("bus.on", "notifier.on")
            .replace("invoice.settled", "ready"),
    );
    put(
        t.path(),
        "checkout.ts",
        &CHECKOUT
            .replace("{ bus }", "{ bus as emitter }")
            .replace("bus.emit", "emitter.emit")
            .replace("invoice.settled", "ready"),
    );
    let mut db = Store::memory().unwrap();
    let snap = publish(t.path(), &mut db, true);
    assert_eq!(events(&snap)[0].metadata["eventKey"], "ready");
    // Valid minimal SCIP document covers the registrar. No synthesized
    // source fallback overwrites authority even when that document has no symbols.
    let path = t.path().join("scope.scip");
    let name = b"billing.ts";
    let mut data = vec![0x12, (name.len() + 2) as u8, 0x0a, name.len() as u8];
    data.extend(name);
    fs::write(&path, data).unwrap();
    index(
        &mut db,
        t.path(),
        "r",
        &IndexOptions {
            scip: vec![path],
            store_source: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(events(&db.snapshot("r").unwrap().unwrap()).is_empty());
}
#[test]
fn direct_static_flow_cross_file_exact_names_and_snapshot() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    put(
        p,
        "a.ts",
        "import {mid} from './b';\nexport function first(){return mid()}",
    );
    put(
        p,
        "b.ts",
        "import {last} from './c';\nexport function mid(){return last()}",
    );
    put(p, "c.ts", "export function last(){return 3}");
    let mut db = Store::memory().unwrap();
    publish(p, &mut db, false);
    let q = || {
        db.query(Some("r"), "explore", &json!({"query":"first last"}))
            .unwrap()["staticFlow"]
            .clone()
    };
    assert_eq!(q()["sites"].as_array().unwrap().len(), 2);
    put(p, "b.ts", "export function mid(){return 3}");
    publish(p, &mut db, false);
    assert!(db
        .query(Some("r"), "explore", &json!({"query":"first last"}))
        .unwrap()["staticFlow"]
        .is_null());
}

#[test]
fn explicit_js_import_private_registry_and_per_listener_ambiguity_refresh_independently() {
    // Ordinary ES2022/NodeNext TypeScript source; the graph is source evidence,
    // not proof that any of these modules execute at runtime.
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    let registry = BUS
        .replace("private listeners", "#listeners")
        .replace("this.listeners", "this.#listeners")
        .replace("[]) fn(payload);", "[]) { fn(payload); }");
    let billing = BILLING.replace("./bus", "./bus.js");
    let checkout = CHECKOUT.replace("./bus", "./bus.js");
    let audit = billing.replace("settleInvoice", "auditInvoice");
    put(p, "bus.ts", &registry);
    put(p, "billing.ts", &billing);
    put(p, "audit.ts", &audit);
    put(p, "checkout.ts", &checkout);
    // Same event, same names, distinct singleton and source owner.
    put(p, "other.ts", &registry);
    put(
        p,
        "other-billing.ts",
        &billing.replace("./bus.js", "./other.js"),
    );
    put(
        p,
        "other-checkout.ts",
        &checkout.replace("./bus.js", "./other.js"),
    );

    type Relation = (String, String, String, String);
    let relation = |from: &str, to: &str, target: &str| -> Relation {
        (
            from.into(),
            "completeCheckout".into(),
            to.into(),
            target.into(),
        )
    };
    let billing_edge = relation("checkout.ts", "billing.ts", "settleInvoice");
    let audit_edge = relation("checkout.ts", "audit.ts", "auditInvoice");
    let other_edge = relation("other-checkout.ts", "other-billing.ts", "settleInvoice");
    let expected = [billing_edge.clone(), audit_edge.clone(), other_edge.clone()]
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
    let without_billing = [audit_edge.clone(), other_edge.clone()]
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();

    let observed = |snapshot: &Snapshot, retained: bool| {
        let nodes = snapshot
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .collect::<Vec<_>>();
        let mut rows = std::collections::BTreeSet::new();
        for edge in events(snapshot) {
            let from = nodes.iter().find(|n| n.id == edge.source).unwrap();
            let to = nodes.iter().find(|n| n.id == edge.target).unwrap();
            assert_eq!(edge.kind, "possible_event_callback");
            assert_eq!(edge.provenance, "heuristic");
            assert_eq!((edge.line, edge.column), (Some(3), Some(2)));
            assert_eq!(edge.metadata["registrationLine"], 3);
            assert_eq!(edge.metadata["registrationColumn"], 0);
            assert_eq!(edge.metadata["registrationExecutionVerified"], false);
            if retained {
                assert_eq!(edge.metadata["eventKey"], "invoice.settled");
            } else {
                assert!(edge.metadata.get("eventKey").is_none());
            }
            assert!(rows.insert((
                from.file_path.clone(),
                from.name.clone(),
                to.file_path.clone(),
                to.name.clone(),
            )));
        }
        rows
    };
    let mut db = Store::memory().unwrap();
    let baseline = publish(p, &mut db, false);
    assert_eq!(observed(&baseline, false), expected);
    assert_eq!(baseline, publish(p, &mut Store::memory().unwrap(), false));

    // Repeated registration of one handler is ambiguous for that handler, not
    // permission to drop the independently registered other listener.
    put(
        p,
        "billing.ts",
        &format!("{billing}\nbus.on('invoice.settled', settleInvoice);"),
    );
    let duplicate = publish(p, &mut db, false);
    assert_eq!(observed(&duplicate, false), without_billing);
    assert_eq!(duplicate, publish(p, &mut Store::memory().unwrap(), false));

    // A real source change removes that listener entirely; the two other
    // source-qualified edges survive, and restoring the original is exact.
    put(
        p,
        "billing.ts",
        &billing.replace("bus.on('invoice.settled', settleInvoice);", ""),
    );
    let removed = publish(p, &mut db, false);
    assert_eq!(observed(&removed, false), without_billing);
    assert_ne!(removed.revision, duplicate.revision);
    assert_eq!(removed, publish(p, &mut Store::memory().unwrap(), false));
    put(p, "billing.ts", &billing);
    assert_eq!(publish(p, &mut db, false), baseline);

    // Explicit .js specifier now names an actual second file as well as a TS
    // source candidate. Do not silently choose one; the independent owner stays.
    put(p, "bus.js", "export const bus = {};");
    let ambiguous = publish(p, &mut db, false);
    assert_eq!(
        observed(&ambiguous, false),
        [other_edge]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
    );
    assert_eq!(ambiguous, publish(p, &mut Store::memory().unwrap(), false));
    fs::remove_file(p.join("bus.js")).unwrap();
    assert_eq!(publish(p, &mut db, false), baseline);

    let retained = publish(p, &mut db, true);
    assert_eq!(observed(&retained, true), expected);
    assert_eq!(retained, publish(p, &mut Store::memory().unwrap(), true));
    assert_eq!(publish(p, &mut db, false), baseline);
}
