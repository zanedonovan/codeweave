//! Sources in registry_fixtures are the MIT upstream's object-registry and closure-collection
//! fixture inputs. Assertions here inspect only provenance-tagged edges, not name search.
use cg_core::{GraphFile, Store};
use cg_indexer::index;
use std::{collections::BTreeMap, fs, path::Path};
use tempfile::tempdir;
fn put(root: &Path, path: &str, data: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}
fn facts(s: &mut Store, root: &Path, family: &str) -> Vec<(String, String, String, String, u32)> {
    index(s, root, "fixture", &Default::default()).unwrap();
    let fs = s.snapshot("fixture").unwrap().unwrap().files;
    let names: BTreeMap<_, _> = fs
        .iter()
        .flat_map(|f| {
            f.nodes
                .iter()
                .map(|n| (n.id.clone(), format!("{}:{}", f.path, n.qualified_name)))
        })
        .collect();
    fs.iter()
        .flat_map(|f: &GraphFile| f.edges.iter())
        .filter(|e| e.metadata["synthesizedBy"] == family)
        .map(|e| {
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.kind, "calls");
            assert!(e.column.is_some());
            (
                names[&e.source].clone(),
                names[&e.target].clone(),
                e.metadata["registeredAt"].as_str().unwrap().into(),
                e.metadata["field"].as_str().unwrap_or("").into(),
                e.line.unwrap(),
            )
        })
        .collect()
}
const MAN: &str = include_str!("registry_fixtures/manager.ts");
const CMDS: &str = include_str!("registry_fixtures/commands.ts");
const REQUEST: &str = include_str!("registry_fixtures/Request.swift");
const DATA: &str = include_str!("registry_fixtures/DataRequest.swift");
#[test]
fn imported_constructor_registry_is_gated_and_relinks_after_deletion() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut s = Store::memory().unwrap();
    for (f, data) in [
        ("manager.ts", MAN),
        ("commands.ts", CMDS),
        ("other/commands.ts", CMDS),
        ("static.ts", include_str!("registry_fixtures/static.ts")),
    ] {
        put(p, f, data);
    }
    let rows = facts(&mut s, p, "object-registry");
    assert_eq!(rows.len(), 3, "{rows:?}");
    for class in ["AddCommand", "RemoveCommand", "MoveCommand"] {
        assert!(rows.iter().any(|(a, b, reg, _, line)| a
            == "manager.ts:CommandManager::executeCommand"
            && b == &format!("commands.ts:{class}::execute")
            && reg == "manager.ts:6"
            && *line == 13));
    }
    // No fallback to a same-named unrelated declaration once the evidenced file vanishes.
    fs::remove_file(p.join("commands.ts")).unwrap();
    assert!(facts(&mut s, p, "object-registry").is_empty());
    put(
        p,
        "manager.ts",
        &MAN.replace("'./commands'", "'./other/commands'"),
    );
    let rebound = facts(&mut s, p, "object-registry");
    assert_eq!(rebound.len(), 3);
    assert!(rebound
        .iter()
        .all(|(_, b, _, _, _)| b.starts_with("other/commands.ts:")));
    fs::remove_file(p.join("manager.ts")).unwrap();
    put(
        p,
        "nested/dispatch/manager.ts",
        &MAN.replace("'./commands'", "'../../other/commands'"),
    );
    let nested = facts(&mut s, p, "object-registry");
    assert_eq!(nested.len(), 3);
    assert!(nested.iter().all(
        |(a, b, _, _, _)| a.starts_with("nested/dispatch/manager.ts:")
            && b.starts_with("other/commands.ts:")
    ));
}
#[test]
fn object_registry_fails_closed_for_static_keys_mixed_entries_reassignment_and_type_imports() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut s = Store::memory().unwrap();
    put(p, "commands.ts", CMDS);
    for bad in [
        MAN.replace("commands[command]", "commands['add']"),
        MAN.replace("commands[command]", "commands[globalKey]"),
        MAN.replace("[Cmd.ADD]", "[computed()]"),
        MAN.replace("[Cmd.ADD]", "[Cmd.REMOVE]"),
        MAN.replace("[Cmd.REMOVE]: RemoveCommand", "...other"),
        MAN.replace("import {", "import type {"),
        MAN.replace("return new", "this.commands = replacement; return new"),
        MAN.replace(
            "return new this.commands[command]().execute();",
            "return function() { return new this.commands[command]().execute(); };",
        ),
    ] {
        put(p, "manager.ts", &bad);
        assert!(facts(&mut s, p, "object-registry").is_empty(), "{bad}");
    }
}
#[test]
fn closure_collection_requires_a_typed_shared_field_and_an_actual_element_call() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut s = Store::memory().unwrap();
    for (f, data) in [
        ("Request.swift", REQUEST),
        ("DataRequest.swift", DATA),
        ("queue.js", include_str!("registry_fixtures/queue.js")),
    ] {
        put(p, f, data);
    }
    put(p,"Other.swift","class Unrelated { var handlers: [() -> Void] = []\n func add(_ handler: @escaping () -> Void) { handlers.append(handler) }\n}\n");
    let got = facts(&mut s, p, "closure-collection");
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got.iter().any(
        |(a, b, reg, k, _)| a == "Request.swift:Request::didCompleteTask"
            && b == "DataRequest.swift:DataRequest::validate"
            && reg == "DataRequest.swift:4"
            && k == "validators"
    ));
    assert!(got.iter().any(
        |(a, b, reg, k, _)| a == "Request.swift:Request::runHandlers"
            && b == "DataRequest.swift:DataRequest::onEvent"
            && reg == "DataRequest.swift:9"
            && k == "handlers"
    ));
    put(
        p,
        "DataRequest.swift",
        &DATA.replace("DataRequest: Request", "DataRequest: Different"),
    );
    assert!(facts(&mut s, p, "closure-collection").is_empty());
    put(p, "DataRequest.swift", DATA);
    put(
        p,
        "Request.swift",
        &REQUEST
            .replace("var handlers: [() -> Void]", "var handlers: [String]")
            .replace("let validators = validators", "let validators = foreign"),
    );
    assert!(facts(&mut s, p, "closure-collection").is_empty());
}
#[test]
fn kotlin_typed_append_and_invoked_element_in_same_class() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut s = Store::memory().unwrap();
    let body="class Items {\n val actions: MutableList<() -> Unit> = mutableListOf()\n fun flush() { actions.forEach { it() } }\n fun attach(callback: () -> Unit) { actions.add(callback) }\n}\n";
    put(p, "Items.kt", body);
    let r = facts(&mut s, p, "closure-collection");
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(r[0].0, "Items.kt:Items::flush");
    assert_eq!(r[0].1, "Items.kt:Items::attach");
    put(p, "Items.kt", &body.replace("it()", "println(it)"));
    assert!(facts(&mut s, p, "closure-collection").is_empty());
}
