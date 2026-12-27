//! Source-identical Nest 11.1.3 class-provider witnesses from the independent
//! diagnostic. No generated or synthetic route target rows.
use super::{mounted, routes, run};
use cg_core::Store;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

const FIXTURE: &str = include_str!("../fixtures/nest_mount_providers.json");
const BILLING: &str = "GET /v1/quote";
const USERS: &str = "GET /users/:id";
const BILLING_MOUNT: &str = "/admin/v1/quote";
const USERS_MOUNT: &str = "/admin/teams/users/:id";

#[derive(Deserialize)]
struct Case {
    name: String,
    files: BTreeMap<String, String>,
    sha256: BTreeMap<String, String>,
    expected: BTreeMap<String, Option<String>>,
}
fn cases() -> Vec<Case> {
    serde_json::from_str(FIXTURE).unwrap()
}
fn put(root: &Path, path: &str, body: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}
fn seed(root: &Path, case: &Case) {
    // All these files are owned by this test fixture; remove only variant files.
    for path in ["services.ts", "foreign/service.ts", "foreign/package.json"] {
        let path = root.join(path);
        if path.is_file() {
            fs::remove_file(path).unwrap();
        }
    }
    let foreign = root.join("foreign");
    if foreign.is_dir() {
        fs::remove_dir(foreign).unwrap();
    }
    assert_eq!(
        case.files.keys().collect::<Vec<_>>(),
        case.sha256.keys().collect::<Vec<_>>()
    );
    for (name, body) in &case.files {
        assert_eq!(
            format!("{:x}", Sha256::digest(body.as_bytes())),
            case.sha256[name],
            "{}:{name}",
            case.name
        );
        put(root, name, body);
    }
}
fn expected(case: &Case) -> BTreeMap<String, String> {
    case.expected
        .iter()
        .filter_map(|(name, path)| Some((name.clone(), path.as_ref()?.clone())))
        .collect()
}
fn identity(st: &Store, root: &Path) -> Vec<Value> {
    let snapshot = st.snapshot("sample").unwrap().unwrap();
    let stored_file = snapshot
        .files
        .iter()
        .find(|f| f.path == "controllers.ts")
        .unwrap();
    let mut result = Vec::new();
    for (symbol, target, occurrence) in [
        (BILLING, "Billing::quote", "BillingModule"),
        (USERS, "Users::lookup", "Users"),
    ] {
        let value = st
            .query(
                Some("sample"),
                "node",
                &json!({"symbol":symbol,"file":"controllers.ts"}),
            )
            .unwrap();
        assert_eq!(value["ambiguous"], false);
        assert_eq!(value["truncated"], false);
        let [node] = value["nodes"].as_array().unwrap().as_slice() else {
            panic!("missing route {symbol}")
        };
        assert_eq!(node["kind"], "route");
        assert_eq!(node["name"], symbol);
        let callees = &node["callees"];
        assert_eq!(callees["truncated"], false);
        let [edge] = callees["edges"].as_array().unwrap().as_slice() else {
            panic!("missing edge {symbol}")
        };
        let [method] = callees["nodes"].as_array().unwrap().as_slice() else {
            panic!("missing handler {symbol}")
        };
        assert_eq!(edge["kind"], "references");
        assert_eq!(edge["from"]["id"], node["id"]);
        assert_eq!(edge["to"]["id"], method["id"]);
        assert_eq!(method["qualifiedName"], target);
        let stored = stored_file
            .nodes
            .iter()
            .find(|n| Some(n.id.as_str()) == node["id"].as_str())
            .unwrap();
        if let Some(mount) = node.get("declaredMount") {
            assert_eq!(mount["runtimeVerified"], false);
            assert_eq!(mount["sourceFile"], "root.ts");
            // The public query deliberately projects five fields. Verify the
            // module identity on the same held indexed route, not a fictional
            // public field; assert the exact public projection as well.
            let evidence = &stored.metadata["declaredMount"];
            assert_eq!(evidence["moduleFile"], "features.ts");
            assert_eq!(
                evidence["module"],
                if symbol == BILLING {
                    "BillingModule"
                } else {
                    "UserModule"
                }
            );
            assert_eq!(
                *mount,
                json!({"path":evidence["path"],"sourceFile":evidence["sourceFile"],
                "line":evidence["line"],"column":evidence["column"],"runtimeVerified":false})
            );
            let source = fs::read_to_string(root.join("root.ts")).unwrap();
            let line = source
                .lines()
                .nth(mount["line"].as_u64().unwrap() as usize - 1)
                .unwrap();
            let utf16 = line
                .encode_utf16()
                .skip(mount["column"].as_u64().unwrap() as usize)
                .collect::<Vec<_>>();
            assert!(String::from_utf16(&utf16).unwrap().starts_with(occurrence));
        } else {
            assert!(stored.metadata.get("declaredMount").is_none());
        }
        result.push(json!({"route":node["id"],"handler":method["id"],"edge":edge,"handlerName":method["qualifiedName"]}));
    }
    result
}
fn raw_controller(st: &Store) -> Value {
    let raw = st.raw_cache("sample").unwrap();
    let (_, file) = raw
        .iter()
        .find(|(_, f)| f.path == "controllers.ts")
        .unwrap();
    serde_json::to_value(file).unwrap()
}
#[test]
fn actual_class_provider_and_export_fixtures_preserve_route_identity_and_converge() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let cases = cases();
    let baseline = cases.iter().find(|c| c.name == "baseline").unwrap();
    seed(root, baseline);
    let mut warm = Store::memory().unwrap();
    let bare = routes(&run(&mut warm, root));
    let ids = identity(&warm, root);
    let raw = raw_controller(&warm);
    assert_eq!(mounted(&warm), expected(baseline));
    for case in &cases {
        seed(root, case);
        let snapshot = run(&mut warm, root);
        assert_eq!(routes(&snapshot), bare, "{}", case.name);
        assert_eq!(identity(&warm, root), ids, "{}", case.name);
        assert_eq!(raw_controller(&warm), raw, "{}", case.name);
        assert_eq!(mounted(&warm), expected(case), "{}", case.name);
        let mut fresh = Store::memory().unwrap();
        assert_eq!(routes(&run(&mut fresh, root)), bare);
        assert_eq!(identity(&fresh, root), ids);
        assert_eq!(mounted(&fresh), mounted(&warm));
        assert_eq!(raw_controller(&fresh), raw);
        let noop = cg_indexer::index(&mut warm, root, "sample", &Default::default()).unwrap();
        assert!(!noop.published && noop.extracted == 0, "{}", case.name);
        assert_eq!(noop.revision, snapshot.revision);
    }
}
#[test]
fn class_provider_lists_refuse_canonical_duplicates_sparse_arrays_and_decoration_conflicts() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let cases = cases();
    let both = cases.iter().find(|c| c.name == "both").unwrap();
    let billing = BTreeMap::from([(BILLING.into(), BILLING_MOUNT.into())]);
    let user = BTreeMap::from([(USERS.into(), USERS_MOUNT.into())]);
    let both_mounts = expected(both);
    let feature = &both.files["features.ts"];
    let services = &both.files["services.ts"];
    let mut store = Store::memory().unwrap();
    for (name, body, expected) in [
        (
            "features.ts",
            feature
                .replace(
                    "UserService as UserProvider, UserSeed",
                    "UserService as UserProvider, UserService as Twin, UserSeed",
                )
                .replace(
                    "providers:[UserProvider,UserSeed]",
                    "providers:[UserProvider,Twin,UserSeed]",
                ),
            &billing,
        ),
        (
            "features.ts",
            feature
                .replace(
                    "UserService as UserProvider, UserSeed",
                    "UserService as UserProvider, UserService as Twin, UserSeed",
                )
                .replace("exports:[UserProvider]", "exports:[UserProvider,Twin]"),
            &billing,
        ),
        (
            "features.ts",
            feature.replace("providers:[BillingService]", "providers:[,BillingService]"),
            &user,
        ),
        (
            "features.ts",
            feature.replace("providers:[BillingService]", "providers:[BillingService,,]"),
            &user,
        ),
        (
            "features.ts",
            feature.replace(
                "providers:[BillingService]",
                "providers:[...BillingService]",
            ),
            &user,
        ),
        (
            "features.ts",
            feature.replace("providers:[BillingService]", "providers:['BillingService']"),
            &user,
        ),
        (
            "features.ts",
            feature
                .replace("providers:[BillingService]", "providers:[BillingService,]")
                .replace("exports:[BillingService]", "exports:[BillingService,]"),
            &both_mounts,
        ),
        (
            "services.ts",
            services.replace(
                "@Injectable() export class UserService",
                "export class UserService",
            ),
            &billing,
        ),
        (
            "services.ts",
            services.replace(
                "@Injectable() export class UserService",
                "@Injectable({}) export class UserService",
            ),
            &billing,
        ),
        (
            "services.ts",
            services.replace(
                "@Injectable() export class UserService",
                "@Injectable() @Injectable() export class UserService",
            ),
            &billing,
        ),
        (
            "services.ts",
            services
                .replace("Injectable, Inject", "Injectable as Real, Inject")
                .replace(
                    "@Injectable() export class UserSeed",
                    "@Real() export class UserSeed",
                )
                .replace(
                    "@Injectable() export class UserService",
                    "class Injectable {}\n@Injectable() export class UserService",
                ),
            &billing,
        ),
        (
            "services.ts",
            services.replace(
                "@Injectable() export class UserService",
                "@Injectable() export class UserService<T>",
            ),
            &billing,
        ),
    ] {
        seed(root, both);
        put(root, name, &body);
        run(&mut store, root);
        assert_eq!(&mounted(&store), expected, "{name}: {body}");
    }
    seed(root, both);
    run(&mut store, root);
    assert_eq!(mounted(&store), both_mounts);
}

#[test]
fn compiler_owned_or_omitted_provider_withholds_only_its_mount() {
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
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let variants = cases();
    let both = variants.iter().find(|c| c.name == "both").unwrap();
    seed(root, both);
    let billing = BTreeMap::from([(BILLING.into(), BILLING_MOUNT.into())]);
    let overlay = tempfile::tempdir().unwrap();
    let artifact = overlay.path().join("provider.scip");
    fs::write(
        &artifact,
        Artifact {
            docs: vec![Doc {
                path: "services.ts".into(),
                text: both.files["services.ts"].clone(),
                encoding: 1,
            }],
        }
        .encode_to_vec(),
    )
    .unwrap();
    let mut covered = Store::memory().unwrap();
    cg_indexer::index(
        &mut covered,
        root,
        "sample",
        &cg_indexer::IndexOptions {
            scip: vec![artifact],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(mounted(&covered), billing);
    let mut warm = Store::memory().unwrap();
    run(&mut warm, root);
    assert_eq!(mounted(&warm), expected(both));
    put(root, ".ignore", "services.ts\n");
    run(&mut warm, root);
    assert_eq!(mounted(&warm), billing);
    fs::remove_file(root.join(".ignore")).unwrap();
    run(&mut warm, root);
    assert_eq!(mounted(&warm), expected(both));
}
