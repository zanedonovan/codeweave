//! Two dirty buffers expose fake full-scan implementations; compare all public graph facts
//! against an independently indexed logical tree. Temporary paths and literals are synthetic.
use super::{fs, symlink, Local, Value};
use cg_core::{GraphFile, Store};
fn empty() -> Local {
    let d = Local::new();
    fs::remove_file(d.root.join("lib.rs")).unwrap();
    fs::create_dir(d.root.join("src")).unwrap();
    d
}
fn put(d: &Local, path: &str, s: &str) {
    fs::write(d.root.join(path), s).unwrap();
}
fn index(d: &Local) -> Value {
    d.checked(&["--repo", "r", "--json", "index", d.root()])
}
fn selected(d: &Local, p: &[&str]) -> Value {
    let mut cmd = vec!["--repo", "r", "--json", "sync", d.root()];
    for x in p {
        cmd.extend(["--path", x]);
    }
    d.checked(&cmd)
}
fn files(d: &Local) -> Vec<GraphFile> {
    Store::open_read_only(&d.db)
        .unwrap()
        .snapshot("r")
        .unwrap()
        .unwrap()
        .files
}
fn rev(d: &Local) -> String {
    Store::open_read_only(&d.db)
        .unwrap()
        .revision("r")
        .unwrap()
        .unwrap()
}
fn caller(d: &Local, id: &str, path: &str) -> Vec<String> {
    let out = d.checked(&["--repo", "r", "--json", "callers", id, "--file", path]);
    let calls = out["edges"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "calls")
        .map(|e| &e["from"]["id"])
        .collect::<Vec<_>>();
    out["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| calls.contains(&&n["id"]))
        .map(|n| n["name"].as_str().unwrap().into())
        .collect()
}
const CALLER: &str = "import { greet } from './api';\nexport function run(){return greet();}";
const ONE: &str = "export function greet(){return 1;}";
const TWO: &str = "export function greet(){return 2;}";
fn seed(d: &Local) {
    put(d, "src/a.ts", CALLER);
    put(d, "src/api.ts", "export { greet } from './b';");
    put(d, "src/b.ts", ONE);
    put(d, "src/d.ts", TWO);
    put(d, "src/other.ts", "export function other(){return 1;}");
    index(d);
}
#[test]
fn scoped_barrel_rebind_preserves_dirty_buffers_and_matches_a_fresh_logical_tree() {
    let d = empty();
    seed(&d);
    assert_eq!(caller(&d, "greet", "src/b.ts"), ["run"]);
    assert!(caller(&d, "greet", "src/d.ts").is_empty());
    let fresh = empty();
    seed(&fresh);
    put(&d, "src/other.ts", "export function broken( { ");
    put(&d, "src/extra.ts", "export function newer(){return 4;}");
    for x in [&d, &fresh] {
        put(x, "src/api.ts", "export { greet } from './d';");
    }
    let scoped = selected(&d, &["src/api.ts", "src/api.ts", "src/missing.ts"]);
    assert_eq!(scoped["sourceChanges"]["filesChecked"], 2);
    assert_eq!(
        scoped["sourceChanges"]["modified"],
        serde_json::json!(["src/api.ts"])
    );
    assert_eq!(scoped["extracted"], 1);
    index(&fresh);
    assert_eq!(files(&d), files(&fresh));
    assert_eq!(rev(&d), rev(&fresh));
    assert_eq!(caller(&d, "greet", "src/d.ts"), ["run"]);
    assert!(caller(&d, "greet", "src/b.ts").is_empty());
    assert_eq!(selected(&d, &["src/api.ts"])["published"], false);
    let delta = d.checked(&["--repo", "r", "--json", "changes", d.root()]);
    assert_eq!(delta["modified"], serde_json::json!(["src/other.ts"]));
    assert_eq!(delta["added"], serde_json::json!(["src/extra.ts"]));
    fs::remove_file(d.root.join("src/d.ts")).unwrap();
    assert_eq!(selected(&d, &["src/d.ts"])["deleted"], 1);
    assert!(caller(&d, "greet", "src/b.ts").is_empty());
    put(&d, "src/d.ts", TWO);
    assert_eq!(
        selected(&d, &["src/d.ts"])["sourceChanges"]["added"],
        serde_json::json!(["src/d.ts"])
    );
    assert_eq!(caller(&d, "greet", "src/d.ts"), ["run"]);
    assert_eq!(files(&d), files(&fresh));
    let before = rev(&d);
    d.fails(
        &["--repo", "r", "sync", d.root(), "--path", "src/other.ts"],
        "extract",
    );
    assert_eq!(rev(&d), before);
}
#[test]
fn scoped_changes_reject_policy_retention_legacy_and_unsafe_input_atomically() {
    let d = empty();
    seed(&d);
    let old = rev(&d);
    let fail = |p: &str, msg: &str| {
        d.fails(&["--repo", "r", "sync", d.root(), "--path", p], msg);
        assert_eq!(rev(&d), old);
    };
    fail("../external.ts", "noncanonical");
    fail("node_modules/x.ts", "excluded");
    put(&d, "src/.gitignore", "api.ts");
    fail("src/api.ts", "full sync required");
    fs::remove_file(d.root.join("src/.gitignore")).unwrap();
    put(&d, "tsconfig.json", "{}");
    fail("src/api.ts", "full sync required");
    fs::remove_file(d.root.join("tsconfig.json")).unwrap();
    put(&d, "src/x.tsx", "const x=<A/>;");
    fail("src/x.tsx", "plain .ts");
    put(&d, "src/unsupported.ts", "export const x = {name: 42};");
    fail("src/unsupported.ts", "full sync required");
    let ext = d.t.path().join("outside.ts");
    fs::write(&ext, "UNREAD_EXTERNAL_MARKER_4815").unwrap();
    symlink(&ext, d.root.join("src/link.ts")).unwrap();
    fail("src/link.ts", "unsafe");
    fs::hard_link(&ext, d.root.join("src/hard.ts")).unwrap();
    fail("src/hard.ts", "regular file");
    symlink(d.t.path(), d.root.join("nested")).unwrap();
    fail("nested/outside.ts", "unsafe");
    let elsewhere = empty();
    d.fails(
        &[
            "--repo",
            "r",
            "sync",
            elsewhere.root(),
            "--path",
            "src/a.ts",
        ],
        "not uniquely bound",
    );
    let alias = d.t.path().join("alias");
    symlink(&d.root, &alias).unwrap();
    d.fails(
        &[
            "--repo",
            "r",
            "sync",
            alias.to_str().unwrap(),
            "--path",
            "src/a.ts",
        ],
        "symlink",
    );
    let separate = empty();
    put(&separate, "src/a.ts", ONE);
    separate.checked(&["--repo", "r", "index", separate.root(), "--store-source"]);
    separate.fails(
        &["--repo", "r", "sync", separate.root(), "--path", "src/a.ts"],
        "full sync required",
    );
    assert_eq!(files(&separate)[0].source.as_deref(), Some(ONE));
}
#[test]
fn authenticated_constructor_retries_only_the_declared_public_instance_member() {
    let d = empty();
    put(&d, "c.ts", "export {Helper as H} from './provider';");
    put(&d,"u.ts","import {H as Local} from './c'; export function use(){const h = new Local(); return h.greet();}");
    put(&d, "decoy.ts", "export class Fake { greet(){return 1;} }");
    put(&d,"t.ts","import type {H} from './c'; export function invalid(){const h = new H(); return h.greet();}");
    put(
        &d,
        "s.ts",
        "import {H} from './c'; export function shadow(H){const h = new H(); return h.greet();}",
    );
    put(&d, "n.ts", "export function unbound(){return greet();}");
    put(&d, "p.ts", ONE);
    put(
        &d,
        "provider.ts",
        "export class Helper { other(){return 4;} }",
    );
    index(&d);
    assert!(caller(&d, "greet", "p.ts").is_empty());
    for def in [
        "static greet(){return 3;}",
        "private greet(){return 4;}",
        "greet(){return 2;}",
    ] {
        put(&d, "provider.ts", &format!("export class Helper {{{def}}}"));
        selected(&d, &["provider.ts"]);
        let got = caller(&d, "greet", "provider.ts");
        if def.starts_with("greet") {
            assert_eq!(got, ["use"])
        } else {
            assert!(got.is_empty(), "{def}: {got:?}")
        }
        assert!(caller(&d, "greet", "decoy.ts").is_empty());
        let status = d.checked(&["--repo", "r", "status"]);
        assert!(status["resolutionHealth"]["attempted"].as_u64().unwrap() > 4);
        assert_eq!(status["resolutionHealth"]["pending"], 0);
    }
    let changes = selected(&d, &["p.ts"]);
    assert_eq!(changes["reused"], files(&d).len());
    assert!(!changes["published"].as_bool().unwrap());
}
#[test]
fn scoped_checked_revision_and_capability_root_are_both_required() {
    let d = empty();
    seed(&d);
    let old = rev(&d);
    put(&d, "src/b.ts", "export function greet(){return 22;}");
    let updated = selected(&d, &["src/b.ts"]);
    assert_ne!(updated["revision"], old);
    // The local CLI binds the descriptor together with the canonical checkout
    // name, including on systems with a symlinked temporary-directory prefix.
    let checkout = d.root.canonicalize().unwrap();
    let root = || fs::File::open(&checkout).unwrap();
    let mut store = Store::open(&d.db).unwrap();
    let err = cg_indexer::sync_paths(&mut store, root(), &checkout, "r", &old, &["src/b.ts".into()])
        .unwrap_err();
    assert!(err.to_string().contains("conflict"), "{err:#}");
    let wrong = empty();
    let err = cg_indexer::sync_paths(
        &mut store,
        fs::File::open(&wrong.root).unwrap(),
        &checkout,
        "r",
        &rev(&d),
        &["src/b.ts".into()],
    )
    .unwrap_err();
    assert!(err.to_string().contains("bound"), "{err:#}");
    assert_eq!(rev(&d), updated["revision"].as_str().unwrap());
    // Manual writer snapshots have no attempt receipt. Unknown is not zero.
    let snap = store.snapshot("r").unwrap().unwrap();
    store.replace(&snap).unwrap();
    let stat = d.checked(&["--repo", "r", "status"]);
    assert!(stat["resolutionHealth"].is_null());
    // Rebuilding identical bytes can restore missing evidence, not cache an unknown receipt.
    assert_eq!(index(&d)["published"], true);
    assert_eq!(
        d.checked(&["--repo", "r", "status"])["resolutionHealth"]["pending"],
        0
    );
}
#[test]
fn scoped_ir_does_not_store_statement_literals_or_publish_a_partial_batch() {
    let d = empty();
    put(
        &d,
        "a.ts",
        "export function alpha(){return 'PRIVATE_SCOPED_IR_TEST_2B813';}",
    );
    put(&d, "b.ts", ONE);
    index(&d);
    let st = Store::open_read_only(&d.db).unwrap();
    let orig = rev(&d);
    assert!(!st
        .derivation_evidence("r", &orig)
        .unwrap()
        .unwrap()
        .to_string()
        .contains("PRIVATE_SCOPED_IR_TEST_2B813"));
    for (_, f) in st.raw_cache("r").unwrap() {
        assert!(f.source.is_none());
        assert!(!serde_json::to_string(&f)
            .unwrap()
            .contains("PRIVATE_SCOPED_IR_TEST_2B813"));
    }
    let before = files(&d);
    put(&d, "a.ts", "export function changed(){return 2;}");
    put(&d, "b.ts", "export const x = {bad: 1};");
    d.fails(
        &[
            "--repo",
            "r",
            "sync",
            d.root(),
            "--path",
            "a.ts",
            "--path",
            "b.ts",
        ],
        "full sync required",
    );
    assert_eq!(files(&d), before);
    assert_eq!(rev(&d), orig);
}

#[test]
fn scoped_proof_declines_resource_queries_and_escaping_module_names() {
    let d = empty();
    put(&d, "src/a.ts", "export function a(){return 1;}");
    for spec in [
        "./dep?token=HARMLESS_IR_MARKER",
        "./dep#HARMLESS_IR_MARKER",
        "./dep%20HARMLESS_IR_MARKER",
        "../../HARMLESS_IR_MARKER",
        ".././HARMLESS_IR_MARKER",
        "./a//HARMLESS_IR_MARKER",
    ] {
        put(
            &d,
            "src/b.ts",
            &format!("import {{a}} from '{spec}'; export function b(){{return a();}}"),
        );
        index(&d);
        let st = Store::open_read_only(&d.db).unwrap();
        let e = st.derivation_evidence("r", &rev(&d)).unwrap().unwrap();
        assert!(e["units"].is_null(), "{spec}");
        assert!(!e.to_string().contains("HARMLESS_IR_MARKER"));
        assert_eq!(e["health"]["pending"], 0);
    }
    put(&d, "src/b.ts", "export { a } from './a';");
    index(&d);
    assert_eq!(selected(&d, &["src/a.ts"])["published"], false);
}

#[test]
fn scoped_static_admission_joins_saved_alias_target_and_signature_not_dirty_source() {
    const EMPTY: &str = "export class Service {}";
    const STRING: &str = "export class Service { static go(x:string){return x;} }";
    const NUMBER: &str = "export class Service { static go(x:number){return x;} }";
    const NILADIC: &str = "export class Service { static go(){return 2;} }";
    const OLD: &str = "import {Service as S} from './a'; export function run(){return S.go('PRIVATE_STATIC_ARG_7E91');}";
    const B_STRING: &str =
        "import {Service as S} from './b'; export function run(){return S.go('b');}";
    const B_NILADIC: &str =
        "import {Service as S} from './b'; export function run(){return S.go();}";
    let d = empty();
    let fresh = empty();
    for t in [&d, &fresh] {
        put(t, "a.ts", EMPTY);
        put(t, "b.ts", EMPTY);
        put(t, "use.ts", OLD);
        index(t);
    }
    let proof = Store::open_read_only(&d.db)
        .unwrap()
        .derivation_evidence("r", &rev(&d))
        .unwrap()
        .unwrap();
    assert!(proof["units"]["use.ts"]["statics"]["needs"]
        .as_array()
        .is_some_and(|v| !v.is_empty()));
    assert!(!proof.to_string().contains("PRIVATE_STATIC_ARG_7E91"));
    // The dirty live caller targets b. The published one targets a.
    put(&d, "use.ts", B_STRING);
    for (path, body) in [("b.ts", STRING), ("a.ts", NUMBER)] {
        put(&d, path, body);
        put(&fresh, path, body);
        assert_eq!(selected(&d, &[path])["published"], true);
        index(&fresh);
        assert_eq!(files(&d), files(&fresh));
        assert_eq!(rev(&d), rev(&fresh));
        assert!(caller(&d, "go", path).is_empty());
    }
    let before = files(&d);
    let at = rev(&d);
    let unchanged = || {
        assert_eq!(files(&d), before);
        assert_eq!(rev(&d), at);
    };
    // True match via *saved* caller; the unselected live edit does not disarm it.
    put(&d, "a.ts", STRING);
    d.fails(
        &["--repo", "r", "sync", d.root(), "--path", "a.ts"],
        "binds an imported static",
    );
    unchanged();
    // True match via selected alias rebinding to b; untouched a.ts stays logically NUMBER.
    d.fails(
        &["--repo", "r", "sync", d.root(), "--path", "use.ts"],
        "binds an imported static",
    );
    unchanged();
    // A formerly incompatible signature and its call change in the same selection.
    put(&d, "b.ts", NILADIC);
    put(&d, "use.ts", B_NILADIC);
    d.fails(
        &[
            "--repo",
            "r",
            "sync",
            d.root(),
            "--path",
            "use.ts",
            "--path",
            "b.ts",
        ],
        "binds an imported static",
    );
    unchanged();
    index(&d);
    assert_eq!(caller(&d, "go", "b.ts"), ["run"]);
    assert!(caller(&d, "go", "a.ts").is_empty());
}

#[test]
fn selected_module_rebinds_typed_local_without_observing_dirty_sibling() {
    let src="class A {go(){return 1}} class B {go(){return 2}}\nexport function use(v:A){return v.go()}\n";
    let active = empty();
    let expected = empty();
    for d in [&active, &expected] {
        put(d, "src/a.ts", src);
        put(d, "src/other.ts", ONE);
        index(d);
    }
    put(&active, "src/other.ts", "export function invalid( {");
    for new in [src.replace("v:A", "v:B"), src.to_string()] {
        for d in [&active, &expected] {
            put(d, "src/a.ts", &new)
        }
        assert!(selected(&active, &["src/a.ts"])["published"]
            .as_bool()
            .unwrap());
        index(&expected);
        assert_eq!(files(&active), files(&expected));
        let fs = files(&active);
        let f = fs.iter().find(|f| f.path == "src/a.ts").unwrap();
        let e = f
            .edges
            .iter()
            .find(|e| e.metadata["basis"] == "es-local-declared-member")
            .unwrap();
        assert_eq!(e.dispatch_semantics(), Some("possible-virtual"));
        let target = f.nodes.iter().find(|n| n.id == e.target).unwrap();
        assert_eq!(
            target.qualified_name,
            if new.contains("v:B") {
                "B::go"
            } else {
                "A::go"
            }
        );
    }
}
