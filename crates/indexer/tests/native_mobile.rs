use cg_core::{Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use tempfile::tempdir;
const EXPO: &str = include_str!("fixtures/native_mobile/expo-ios.json");
const PAIRED: &str = include_str!("fixtures/native_mobile/expo-platforms.json");
const RN: &str = include_str!("fixtures/native_mobile/rn-legacy.json");
const FABRIC: &str = include_str!("fixtures/native_mobile/fabric.json");
fn put(p: &Path, f: &str, s: &str) {
    let f = p.join(f);
    fs::create_dir_all(f.parent().unwrap()).unwrap();
    fs::write(f, s).unwrap()
}
fn seed(p: &Path, json: &str) {
    for (f, s) in serde_json::from_str::<BTreeMap<String, String>>(json).unwrap() {
        put(p, &f, &s)
    }
}
fn edit(p: &Path, path: &str, change: impl FnOnce(String) -> String) {
    put(p, path, &change(fs::read_to_string(p.join(path)).unwrap()))
}
fn snapshot(p: &Path, db: &mut Store) -> Snapshot {
    index(db, p, "mobile", &Default::default()).unwrap();
    db.snapshot("mobile").unwrap().unwrap()
}
type Pair = (String, String, String, String, String);
fn pair(src: &str, kind: &str, file: &str, name: &str, label: &str) -> Pair {
    (
        src.into(),
        kind.into(),
        file.into(),
        name.into(),
        label.into(),
    )
}
fn links(s: &Snapshot) -> BTreeSet<Pair> {
    let ids = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect::<BTreeMap<_, _>>();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| {
            matches!(
                e.metadata["synthesizedBy"].as_str(),
                Some(
                    "jsx-render"
                        | "fabric-component-provider"
                        | "mobile-native-call"
                        | "mobile-platform-alternative"
                )
            )
        })
        .map(|e| {
            let (a, b) = (ids[&e.source], ids[&e.target]);
            assert_eq!(e.provenance, "heuristic");
            (
                a.name.clone(),
                e.kind.clone(),
                b.file_path.clone(),
                b.name.clone(),
                e.metadata["synthesizedBy"].as_str().unwrap().into(),
            )
        })
        .collect()
}
fn call(src: &str, file: &str, name: &str) -> Pair {
    pair(src, "calls", file, name, "mobile-native-call")
}
fn alternatives(method: &str, a: &str, b: &str) -> BTreeSet<Pair> {
    [a, b]
        .into_iter()
        .map(|p| {
            pair(
                method,
                "platform_alternative",
                p,
                method,
                "mobile-platform-alternative",
            )
        })
        .collect()
}
fn assert_names_at_source_spans(s: &Snapshot, p: &Path) {
    for file in &s.files {
        let source = fs::read_to_string(p.join(&file.path)).unwrap();
        for n in &file.nodes {
            if !matches!(
                n.metadata["synthesizedBy"].as_str(),
                Some("expo-module" | "rn-export" | "fabric-spec")
            ) {
                continue;
            }
            assert_eq!(n.start_line, n.end_line);
            let line = source
                .lines()
                .nth(n.start_line as usize - 1)
                .unwrap()
                .encode_utf16()
                .collect::<Vec<_>>();
            assert_eq!(
                String::from_utf16(&line[n.start_column as usize..n.end_column as usize]).unwrap(),
                n.name
            );
        }
    }
}
fn add_rn_sdk(p: &Path) {
    edit(p, "RNThing.java", |s| {
        format!("import com.facebook.react.bridge.ReactContextBaseJavaModule;\nimport com.facebook.react.bridge.ReactMethod;\n{s}")
    });
    edit(p, "RNThing.m", |s| {
        format!("#import <React/RCTBridgeModule.h>\n{s}")
    });
}
#[test]
fn actual_expo_factory_and_literal_native_registration_match_not_strings_or_same_method_names() {
    let d = tempdir().unwrap();
    let p = d.path();
    seed(p, EXPO);
    let mut db = Store::memory().unwrap();
    let native = "ios/HapticsModule.swift";
    let method = "uniqueExpoHapticCall";
    let src = fs::read_to_string(p.join(native)).unwrap();
    put(
        p,
        "ios/Spoof.swift",
        &src.replace("import ExpoModulesCore", "import Imitation"),
    );
    put(
        p,
        "ios/Other.swift",
        &src.replace("HapticsModule", "Other")
            .replace("ExpoHaptics", "OtherModule"),
    );
    put(p,"src/fake.ts","import { requireNativeModule } from 'expo-modules-core-like';const a=requireNativeModule('ExpoHaptics');export function nope(){a.uniqueExpoHapticCall()}");
    put(p,"src/shadow.ts","import {requireNativeModule} from 'expo-modules-core';const a=requireNativeModule('ExpoHaptics');export function fake(a:any){a.uniqueExpoHapticCall()}");
    put(p,"src/dynamic.ts","import {requireNativeModule} from 'expo-modules-core';const a=requireNativeModule(someName);export function fake(){a.uniqueExpoHapticCall()}");
    let initial = snapshot(p, &mut db);
    let expected = BTreeSet::from([call("impactAsync", native, method)]);
    assert_eq!(links(&initial), expected);
    assert_names_at_source_spans(&initial, p);
    put(p,"src/recovered.ts","import { requireNativeModule } from 'expo-modules-core';const a=requireNativeModule('ExpoHaptics');export function nope(){a.uniqueExpoHapticCall()}
const broken=;");
    assert!(index(&mut db, p, "mobile", &Default::default()).is_err());
    let last = db.snapshot("mobile").unwrap().unwrap();
    assert_eq!(last.revision, initial.revision);
    assert_eq!(links(&last), expected);
    fs::remove_file(p.join("src/recovered.ts")).unwrap();
    put(
        p,
        "ios/Duplicate.swift",
        &src.replace("HapticsModule", "Duplicate")
            .replace(method, "anotherMethod"),
    );
    assert!(links(&snapshot(p, &mut db)).is_empty());
    fs::remove_file(p.join("ios/Duplicate.swift")).unwrap();
    put(p, "src/package.json", "{}");
    let nested = snapshot(p, &mut db);
    assert_ne!(initial.revision, nested.revision);
    assert!(links(&nested).is_empty());
    fs::remove_file(p.join("src/package.json")).unwrap();
    assert_eq!(links(&snapshot(p, &mut db)), expected);
    put(
        p,
        native,
        &src.replace(
            "    AsyncFunction",
            "    Property(\"uniqueExpoHapticCall\") { return false }\n    AsyncFunction",
        ),
    );
    assert!(links(&snapshot(p, &mut db)).is_empty());
    fs::remove_file(p.join(native)).unwrap();
    assert!(links(&snapshot(p, &mut db)).is_empty());
}
#[test]
fn expo_closed_generic_function_can_have_distinct_platform_implementations_not_an_interplatform_call(
) {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    seed(p, PAIRED);
    let kt = "android/BatteryModule.kt";
    let ios = "ios/BatteryModule.swift";
    let method = "getBatteryLevelAsync";
    put(p,"run.ts","import { requireNativeModule as load } from 'expo-modules-core';const station=load('ExpoBattery');export function read(){station.getBatteryLevelAsync()}");
    assert_eq!(
        links(&snapshot(p, &mut db)),
        BTreeSet::from([call("read", ios, method)])
    );
    edit(p, kt, |s| {
        format!("import expo.modules.kotlin.modules.ModuleDefinition\n{s}")
    });
    let s = snapshot(p, &mut db);
    let mut expect = alternatives(method, kt, ios);
    expect.extend([call("read", kt, method), call("read", ios, method)]);
    assert_eq!(links(&s), expect);
    assert_names_at_source_spans(&s, p);
    let native_id = s
        .files
        .iter()
        .find(|f| f.path == ios)
        .unwrap()
        .nodes
        .iter()
        .find(|r| r.name == method)
        .unwrap()
        .id
        .clone();
    for (query, expected) in [("callees", false), ("callers", true)] {
        let v = db
            .query(Some("mobile"), query, &json!({"symbol":method,"file":ios}))
            .unwrap();
        assert_eq!(v["root"]["id"], native_id);
        let neighbours = v["nodes"].as_array().unwrap();
        assert_eq!(
            neighbours
                .iter()
                .any(|r| r["filePath"] == "run.ts" && r["name"] == "read"),
            expected
        );
        assert!(neighbours.iter().all(|r| r["filePath"] != kt));
    }
}
#[test]
fn legacy_sdk_imports_and_export_macro_have_per_module_identity_and_suppress_unrelated_code() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    seed(p, RN);
    assert!(links(&snapshot(p, &mut db)).is_empty());
    add_rn_sdk(p);
    let a = "RNThing.java";
    let b = "RNThing.m";
    let m = "uniquePingMethod";
    let mut expect = alternatives(m, a, b);
    expect.extend([call("ping", a, m), call("ping", b, m)]);
    let s = snapshot(p, &mut db);
    assert_eq!(links(&s), expect);
    assert_names_at_source_spans(&s, p);
    let j = fs::read_to_string(p.join(a)).unwrap();
    let objc = fs::read_to_string(p.join(b)).unwrap();
    put(
        p,
        "Wrong.java",
        &j.replace(
            "com.facebook.react.bridge.ReactMethod",
            "com.example.ReactMethod",
        )
        .replace("class RNThing", "class Wrong")
        .replace("return \"RNThing\"", "return \"Different\""),
    );
    put(
        p,
        "Wrong.m",
        &objc
            .replace(
                "#import <React/RCTBridgeModule.h>",
                "#import <Fake/RCTBridgeModule.h>",
            )
            .replace("@implementation RNThing", "@implementation Wrong"),
    );
    put(
        p,
        "Inactive.m",
        &objc.replace(
            "RCT_EXPORT_MODULE()",
            "#if 0\nRCT_EXPORT_MODULE(RNThing)\n#endif",
        ),
    );
    put(p,"Shadow.ts","import {NativeModules} from 'react-native';export function spoof(NativeModules:any){return NativeModules.RNThing.uniquePingMethod()}");
    assert_eq!(links(&snapshot(p, &mut db)), expect);
    put(p, "Duplicate.java", "import com.facebook.react.bridge.ReactContextBaseJavaModule; public class Duplicate extends ReactContextBaseJavaModule { public String getName(){return \"RNThing\";} }");
    assert_eq!(
        links(&snapshot(p, &mut db)),
        BTreeSet::from([call("ping", b, m)])
    );
    fs::remove_file(p.join("Duplicate.java")).unwrap();
    put(
        p,
        b,
        &objc.replace("RCT_EXPORT_MODULE()", "RCT_EXPORT_MODULE(Different)"),
    );
    assert_eq!(
        links(&snapshot(p, &mut db)),
        BTreeSet::from([call("ping", a, m)])
    );
}
#[test]
fn legacy_java_explicit_qualified_sdk_and_export_guard_transitions() {
    let d = tempdir().unwrap();
    let p = d.path();
    seed(p, RN);
    add_rn_sdk(p);
    fs::remove_file(p.join("RNThing.m")).unwrap();
    let path = "RNThing.java";
    let j = fs::read_to_string(p.join(path)).unwrap();
    let expected = BTreeSet::from([call("ping", path, "uniquePingMethod")]);
    let mut db = Store::memory().unwrap();
    assert_eq!(links(&snapshot(p, &mut db)), expected);
    let qualified = j
        .replace(
            "import com.facebook.react.bridge.ReactContextBaseJavaModule;\n",
            "",
        )
        .replace("import com.facebook.react.bridge.ReactMethod;\n", "")
        .replace(
            "extends ReactContextBaseJavaModule",
            "extends com.facebook.react.bridge.ReactContextBaseJavaModule",
        )
        .replace("@ReactMethod", "@com.facebook.react.bridge.ReactMethod")
        .replace("public String getName", "public java.lang.String getName");
    put(p, path, &qualified);
    assert_eq!(links(&snapshot(p, &mut db)), expected);
    for changed in [
        j.replace(
            "import com.facebook.react.bridge.ReactMethod;",
            "import com.facebook.react.bridge.*;",
        ),
        j.replace("public String getName()", "private String getName()"),
        j.replace("public String getName()", "public static String getName()"),
        j.replace(
            "public String getName()",
            "public String getName(int ignored)",
        ),
        j.replace("public String getName()", "public Object getName()"),
        j.replace(
            "return \"RNThing\";",
            "int observed = 0; return \"RNThing\";",
        ),
        j.replace("return \"RNThing\";", "return \"RN\" + \"Thing\";"),
        j.replace("@ReactMethod public void", "@ReactMethod private void"),
        j.replace(
            "@ReactMethod public void",
            "@ReactMethod public static void",
        ),
        j.replace("@ReactMethod public void", "public void"),
        j.replace(
            "@ReactMethod public void",
            "public String getName(int unused) { return \"RNThing\"; }\n @ReactMethod public void",
        ),
    ] {
        put(p, path, &changed);
        assert!(links(&snapshot(p, &mut db)).is_empty(), "{changed}");
    }
    put(p, path, &j);
    assert_eq!(links(&snapshot(p, &mut db)), expected);
    assert_eq!(
        snapshot(p, &mut db),
        snapshot(p, &mut Store::memory().unwrap())
    );
}

#[test]
fn fabric_spec_is_not_its_native_implementation_require_exact_project_provider_class_and_spec_directory(
) {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    seed(p, FABRIC);
    let js = pair(
        "App",
        "calls",
        "spec/MyViewNativeComponent.ts",
        "MyView",
        "jsx-render",
    );
    let native = pair(
        "MyView",
        "implements_native_view",
        "ios/MyView.mm",
        "MappedView",
        "fabric-component-provider",
    );
    assert_eq!(links(&snapshot(p, &mut db)), BTreeSet::from([js.clone()]));
    let cfg = json!({"name":"app","dependencies":{"react-native":"*"},"codegenConfig":{"name":"AppSpec","type":"components","jsSrcsDir":"spec","ios":{"componentProvider":{"MyView":"MappedView"}}}});
    put(p, "package.json", &cfg.to_string());
    edit(p, "ios/MyView.mm", |s| {
        format!(
            "#import <React/RCTViewComponentView.h>\n{}",
            s.replace("MyViewView", "MappedView")
                .replace("UIView", "RCTViewComponentView")
        )
    });
    let final_ = snapshot(p, &mut db);
    assert_eq!(links(&final_), BTreeSet::from([js.clone(), native]));
    assert_names_at_source_spans(&final_, p);
    for (k, v) in [
        ("jsSrcsDir", json!("unrelated")),
        ("type", json!("modules")),
        ("ios", json!({"componentProvider":{"MyView":"MyViewView"}})),
    ] {
        let mut f = cfg.clone();
        f["codegenConfig"][k] = v;
        put(p, "package.json", &f.to_string());
        assert_eq!(links(&snapshot(p, &mut db)), BTreeSet::from([js.clone()]));
    }
}
#[test]
fn three_unbound_reference_event_fixtures_never_become_receiver_proven_channel_dispatch() {
    for raw in [
        include_str!("fixtures/native_mobile/event-java.json"),
        include_str!("fixtures/native_mobile/event-objc.json"),
        include_str!("fixtures/native_mobile/event-wrapper.json"),
    ] {
        let d = tempdir().unwrap();
        let p = d.path();
        seed(p, raw);
        let mut db = Store::memory().unwrap();
        let s = snapshot(p, &mut db);
        let ids = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, &n.file_path))
            .collect::<BTreeMap<_, _>>();
        assert!(!s
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .any(|e| e.kind == "calls" && ids[&e.source] != ids[&e.target]));
    }
}

#[test]
fn exact_scip_document_owns_js_or_native_source_and_cannot_create_uniqueness() {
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
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    for (covered, duplicate) in [
        ("src/index.ts", false),
        ("ios/HapticsModule.swift", false),
        ("ios/Duplicate.swift", true),
    ] {
        let d = tempdir().unwrap();
        let p = d.path().join("repo");
        seed(&p, EXPO);
        let mut st = Store::memory().unwrap();
        assert_eq!(links(&snapshot(&p, &mut st)).len(), 1);
        if duplicate {
            let code = fs::read_to_string(p.join("ios/HapticsModule.swift")).unwrap();
            put(
                &p,
                covered,
                &code
                    .replace("HapticsModule", "Duplicate")
                    .replace("uniqueExpoHapticCall", "other"),
            );
            assert!(links(&snapshot(&p, &mut st)).is_empty());
        }
        let file = d.path().join("strict.scip");
        fs::write(
            &file,
            Idx {
                docs: vec![Doc {
                    path: covered.into(),
                    text: fs::read_to_string(p.join(covered)).unwrap(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        index(
            &mut st,
            &p,
            "mobile",
            &IndexOptions {
                scip: vec![file],
                ..Default::default()
            },
        )
        .unwrap();
        let snapshot = st.snapshot("mobile").unwrap().unwrap();
        assert!(links(&snapshot).is_empty());
        let file = snapshot.files.iter().find(|f| f.path == covered).unwrap();
        assert!(file
            .nodes
            .iter()
            .any(|n| n.metadata.get("scipDocumentHash").is_some()));
        assert!(!file
            .nodes
            .iter()
            .any(|n| n.metadata["synthesizedBy"] == "expo-module"));
    }
}

#[test]
fn actual_legacy_bridge_names_drop_one_prefix_for_explicit_and_default_without_name_join() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    put(
        p,
        "package.json",
        r#"{"dependencies":{"react-native":"0.73.0"}}"#,
    );
    put(p,"entry.ts","import {NativeModules as N} from 'react-native'; export function good(){N.Payments.pay()} export function doubled(){N.RCTBills.pay()} export function wrong(){N.RCTPayments.pay()} export function bare(pay:any){pay()}");
    let obj = |class: &str, name: &str| {
        format!("#import <React/RCTBridgeModule.h>\n@implementation {class}\nRCT_EXPORT_MODULE({name})\nRCT_EXPORT_METHOD(pay) {{}}\n@end\n")
    };
    put(p, "Pay.m", &obj("Provider", "RCTPayments"));
    put(p, "Bills.m", &obj("RKRCTBills", ""));
    let wanted = BTreeSet::from([
        call("good", "Pay.m", "pay"),
        call("doubled", "Bills.m", "pay"),
    ]);
    assert_eq!(links(&snapshot(p, &mut db)), wanted);
    put(p, "Empty.m", &obj("Empty", "RCT"));
    put(p, "Collision.m", &obj("RKPayments", ""));
    assert_eq!(
        links(&snapshot(p, &mut db)),
        BTreeSet::from([call("doubled", "Bills.m", "pay")])
    );
    fs::remove_file(p.join("Collision.m")).unwrap();
    assert_eq!(links(&snapshot(p, &mut db)), wanted);
    put(
        p,
        "package.json",
        r#"{"dependencies":{"react-native":"*"}}"#,
    );
    put(p, "Plain.m", &obj("ProviderOther", "Billing"));
    put(p,"plain.ts","import {NativeModules as N} from 'react-native'; export function billing(){N.Billing.pay()}");
    assert_eq!(
        links(&snapshot(p, &mut db)),
        BTreeSet::from([call("billing", "Plain.m", "pay")])
    );
    put(
        p,
        "package.json",
        r#"{"dependencies":{"react-native":"npm:other@0.73.0"}}"#,
    );
    assert!(links(&snapshot(p, &mut db)).is_empty());
}
#[test]
fn overlong_registered_method_ids_remain_bounded_scoped_and_targetable() {
    let d = tempdir().unwrap();
    let p = d.path();
    seed(p, EXPO);
    let load = |db: &mut Store| {
        let s = snapshot(p, db);
        let pairs = links(&s);
        let rows = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .filter(|n| n.metadata["synthesizedBy"] == "expo-module" && n.kind == "method")
            .map(|n| (n.name.clone(), n.id.clone()))
            .collect::<BTreeMap<_, _>>();
        (pairs, rows)
    };
    let mut db = Store::memory().unwrap();
    let (_, short) = load(&mut db);
    let (n, i) = short.first_key_value().unwrap();
    assert_eq!(i, "expo-module:d05bfeb138f59dff7d6060437db67b29");
    let a = "a".repeat(900);
    let b = format!("{}b", &a[..899]);
    for f in ["ios/HapticsModule.swift", "src/index.ts"] {
        edit(p, f, |s| s.replace(n, &a));
    }
    let (edges, rows) = load(&mut db);
    let first = rows[&a].clone();
    assert!(first.starts_with("expo-module:") && first.len() == "expo-module:".len() + 32);
    assert!(edges
        .iter()
        .any(|e| e.3 == a && e.4 == "mobile-native-call"));
    for f in ["ios/HapticsModule.swift", "src/index.ts"] {
        edit(p, f, |s| s.replace(&a, &b));
    }
    let (edges, rows) = load(&mut db);
    assert_ne!(rows[&b], first);
    assert!(rows[&b].len() == "expo-module:".len() + 32 && edges.iter().any(|e| e.3 == b));
    assert_eq!((edges, rows), load(&mut Store::memory().unwrap()));
}

#[path = "native_mobile/identity_migration.rs"]
mod identity_migration;

mod kotlin_legacy_exports {
    use super::*;
    const MODULE: &str = "android/bridge/BluetoothModule.kt";
    const PROVIDER: &str = "android/bridge/BluetoothPackage.java";
    const KT: &str =
        include_str!("../../../verification/kotlin_rn28/fixture/android/bridge/BluetoothModule.kt");
    const JAVA: &str = include_str!(
        "../../../verification/kotlin_rn28/fixture/android/bridge/BluetoothPackage.java"
    );
    const JS: &str = include_str!("../../../verification/kotlin_rn28/fixture/index.ts");
    const PKG: &str = include_str!("../../../verification/kotlin_rn28/fixture/package.json");
    fn populate(p: &Path) {
        for (f, s) in [
            (MODULE, KT),
            (PROVIDER, JAVA),
            ("index.ts", JS),
            ("package.json", PKG),
        ] {
            put(p, f, s);
        }
    }
    fn qualified(s: &Snapshot) -> BTreeSet<(String, String)> {
        let ids: BTreeMap<_, _> = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, n))
            .collect();
        s.files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "kotlin-explicit-legacy-factory")
            .map(|e| {
                assert_eq!(e.kind, "calls");
                assert_eq!(e.metadata["runtimeVerified"], false);
                assert_eq!(e.metadata["hostActivationVerified"], false);
                assert_eq!(ids[&e.target].file_path, MODULE);
                assert!(
                    ids[&e.target]
                        .qualified_name
                        .starts_with("com.example::BluetoothModule::")
                );
                assert!(e.line.is_some() && e.column.is_some());
                (ids[&e.source].name.clone(), ids[&e.target].name.clone())
            })
            .collect()
    }
    fn expected() -> BTreeSet<(String, String)> {
        BTreeSet::from([
            ("scan".into(), "startScan".into()),
            ("stop".into(), "stopScan".into()),
        ])
    }
    #[test]
    fn exact_kotlin_legacy_exports_require_factory_and_both_source_identities() {
        let d = tempdir().unwrap();
        let p = d.path();
        populate(p);
        let mut db = Store::memory().unwrap();
        let initial = snapshot(p, &mut db);
        assert_eq!(qualified(&initial), expected());
        assert_eq!(qualified(&snapshot(p, &mut db)), expected());
        for body in [
            KT.replace(
                "import com.facebook.react.bridge.ReactMethod",
                "import fake.ReactMethod",
            ),
            KT.replace("class BluetoothModule", "open class BluetoothModule"),
            KT.replace(
                "ReactContextBaseJavaModule(ctx)",
                "ReactContextBaseJavaModule(other)",
            ),
            KT.replace("override fun getName(): String", "fun getName(): String"),
            KT.replace("BluetoothManager", "WrongModule"),
        ] {
            put(p, MODULE, &body);
            assert!(qualified(&snapshot(p, &mut db)).is_empty(), "{body}");
        }
        for body in [
            KT.replace(
                "@ReactMethod fun startScan",
                "@ReactMethod internal fun startScan",
            ),
            KT.replace(
                "@ReactMethod fun startScan",
                "@ReactMethod @JvmName(\"renamed\") fun startScan",
            ),
            KT.replace(
                "@ReactMethod fun startScan",
                "@ReactMethod suspend fun startScan",
            ),
            KT.replace(
                "@ReactMethod fun startScan",
                "@ReactMethod private fun startScan",
            ),
            KT.replace("cb: Callback", "cb: Callback?"),
            KT.replace("cb: Callback", "cb: Callback = cb"),
            KT.replace("@ReactMethod fun startScan", "fun startScan"),
            KT.replace(
                "@ReactMethod() public fun stopScan(): Unit {}",
                "@ReactMethod() public fun stopScan(): Unit {}\n  fun `startScan`() {}",
            ),
        ] {
            put(p, MODULE, &body);
            assert_eq!(
                qualified(&snapshot(p, &mut db)),
                BTreeSet::from([("stop".into(), "stopScan".into())]),
                "{body}"
            );
        }
        put(p, MODULE, KT);
        for body in [
            JAVA.replace("new BluetoothModule(ctx)", "new other.BluetoothModule(ctx)"),
            JAVA.replace("Collections.singletonList", "Collections.emptyList"),
            JAVA.replace("public final class", "public abstract class"),
            JAVA.replace("createViewManagers", "differentViewManagers"),
        ] {
            put(p, PROVIDER, &body);
            assert!(qualified(&snapshot(p, &mut db)).is_empty(), "{body}");
        }
        fs::remove_file(p.join(PROVIDER)).unwrap();
        assert!(qualified(&snapshot(p, &mut db)).is_empty());
        put(p, PROVIDER, JAVA);
        for manifest in [
            "{\"dependencies\":{\"react-native\":\"0.73.0\"}}",
            "{\"dependencies\":{\"react-native\":\"npm:fake@0.74.0\"}}",
            "{\"dependencies\":{\"react-native\":\"0.74.0\"},\"overrides\":{}}",
        ] {
            put(p, "package.json", manifest);
            assert!(qualified(&snapshot(p, &mut db)).is_empty());
        }
        put(p, "package.json", PKG);
        put(p, "android/package.json", "{}");
        assert!(qualified(&snapshot(p, &mut db)).is_empty());
        fs::remove_file(p.join("android/package.json")).unwrap();
        put(p, "index.ts", &JS.replace("'react-native'", "'fake-rn'"));
        assert!(qualified(&snapshot(p, &mut db)).is_empty());
        put(p, "index.ts", JS);
        let warm = snapshot(p, &mut db);
        let fresh = snapshot(p, &mut Store::memory().unwrap());
        assert_eq!(qualified(&warm), expected());
        assert_eq!(warm, fresh);
    }
    #[test]
    fn kotlin_legacy_supported_signature_and_provider_boundaries_retract_and_restore() {
        let d = tempdir().unwrap();
        let p = d.path();
        populate(p);
        let mut db = Store::memory().unwrap();
        assert_eq!(qualified(&snapshot(p, &mut db)), expected());
        // Valid but outside the deliberately narrow source profile, or
        // intentional invalid/missing source authority, must not overclaim.
        let stop_only = BTreeSet::from([("stop".into(), "stopScan".into())]);
        for body in [
            KT.replace("import com.facebook.react.bridge.Callback\n", ""),
            KT.replace(
                "fun startScan(cb: Callback) {cb.invoke(\"ok\")}",
                "fun startScan(cb: Callback): Int {return 1}",
            ),
            KT.replace(
                "fun startScan(cb: Callback) {cb.invoke(\"ok\")}",
                "fun startScan(cb: Callback) = cb.invoke(\"ok\")",
            ),
            KT.replace(
                "@ReactMethod fun startScan",
                "@ReactMethod @JvmName(\"startScan\") fun startScan",
            ),
        ] {
            put(p, MODULE, &body);
            assert_eq!(qualified(&snapshot(p, &mut db)), stop_only, "{body}");
        }
        for body in [
            KT.replace("getName(): String = \"BluetoothManager\"", "getName(): String {return \"BluetoothManager\"}"),
            KT.replace("getName(): String = \"BluetoothManager\"", "getName(): String = \"BluetoothManager\"\n fun getName(ignored: Int): String = \"BluetoothManager\""),
            KT.replace("BluetoothModule(ctx: ReactApplicationContext)", "BluetoothModule(val ctx: ReactApplicationContext)"),
            KT.replace("BluetoothModule(ctx: ReactApplicationContext)", "BluetoothModule(ctx: ReactApplicationContext, unused: Int)"),
            KT.replace("  override fun getName()", "  val other = 1\n  override fun getName()"),
            KT.replace("@ReactMethod fun startScan", "@ReactMethod @JvmName(name = \"renamed\") fun startScan"),
        ] {
            put(p, MODULE, &body);
            assert!(qualified(&snapshot(p, &mut db)).is_empty(), "{body}");
        }
        put(p, MODULE, KT);
        put(
            p,
            PROVIDER,
            &JAVA.replace(
                "Collections.emptyList()",
                "java.util.Collections.emptyList()",
            ),
        );
        assert_eq!(qualified(&snapshot(p, &mut db)), expected());
        for body in [
            JAVA.replace("public final class", "public class"),
            JAVA.replace(
                "Collections.emptyList()",
                "new java.util.ArrayList<ViewManager>()",
            ),
        ] {
            put(p, PROVIDER, &body);
            assert!(qualified(&snapshot(p, &mut db)).is_empty(), "{body}");
        }
        put(p, PROVIDER, JAVA);
        let warm = snapshot(p, &mut db);
        assert_eq!(qualified(&warm), expected());
        assert_eq!(warm, snapshot(p, &mut Store::memory().unwrap()));
    }
    #[test]
    fn ineligible_competitors_and_compiler_authority_cannot_make_kotlin_provider_unique() {
        let d = tempdir().unwrap();
        let p = d.path();
        populate(p);
        let mut db = Store::memory().unwrap();
        assert_eq!(qualified(&snapshot(p, &mut db)), expected());
        for (path, src) in [
            (
                "Other.kt",
                KT.replace("BluetoothModule", "Other")
                    .replace("class Other", "open class Other"),
            ),
            (
                "Duplicate.kt",
                "package com.example\nclass `BluetoothModule` {}\n".into(),
            ),
            (
                "Other.java",
                "package com.example; record BluetoothModule(int v) {}\n".into(),
            ),
            (
                "SdkFake.kt",
                "package com.facebook.react.bridge\nannotation class ReactMethod\n".into(),
            ),
            (
                "OtherPackage.java",
                JAVA.replace("BluetoothPackage", "OtherPackage")
                    .replace("Collections.singletonList", "List.of"),
            ),
        ] {
            put(p, path, &src);
            assert!(qualified(&snapshot(p, &mut db)).is_empty(), "{path}");
            fs::remove_file(p.join(path)).unwrap();
            assert_eq!(qualified(&snapshot(p, &mut db)), expected(), "{path}");
        }
        for path in [MODULE, PROVIDER, "index.ts"] {
            let proof = p.join("proof.scip");
            let mut bytes = vec![0x12, 2 + path.len() as u8, 0x0a, path.len() as u8];
            bytes.extend_from_slice(path.as_bytes());
            fs::write(&proof, bytes).unwrap();
            let opts = IndexOptions {
                scip: vec![proof.clone()],
                ..Default::default()
            };
            let mut separate = Store::memory().unwrap();
            index(&mut separate, p, "mobile", &opts).unwrap();
            assert!(
                qualified(&separate.snapshot("mobile").unwrap().unwrap()).is_empty(),
                "{path}"
            );
            fs::remove_file(proof).unwrap();
        }
        // Covering an otherwise unsupported competitor must not make the
        // remaining Kotlin identity unique.
        put(
            p,
            "Other.kt",
            &KT.replace("BluetoothModule", "Other")
                .replace("class Other", "open class Other"),
        );
        let path = "Other.kt";
        let proof = p.join("proof.scip");
        let mut bytes = vec![0x12, 2 + path.len() as u8, 0x0a, path.len() as u8];
        bytes.extend_from_slice(path.as_bytes());
        fs::write(&proof, bytes).unwrap();
        let mut separate = Store::memory().unwrap();
        index(
            &mut separate,
            p,
            "mobile",
            &IndexOptions {
                scip: vec![proof],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(qualified(&separate.snapshot("mobile").unwrap().unwrap()).is_empty());
    }
    #[test]
    fn reflected_export_names_duplicate_manifest_and_unsupported_registration_abstain() {
        let d = tempdir().unwrap();
        let p = d.path();
        populate(p);
        let mut db = Store::memory().unwrap();
        assert_eq!(qualified(&snapshot(p, &mut db)), expected());
        for annotation in [
            "@JvmName(\"stopScan\")",
            "@`JvmName`(\"stopScan\")",
            "@kotlin.jvm . JvmName(\"stopScan\")",
        ] {
            put(
                p,
                MODULE,
                &KT.replace(
                    "@ReactMethod fun startScan",
                    &format!("@ReactMethod {annotation} fun startScan"),
                ),
            );
            assert!(qualified(&snapshot(p, &mut db)).is_empty(), "{annotation}");
        }
        put(p, MODULE, KT);
        put(
            p,
            "package.json",
            r#"{"dependencies":{"react-native":"0.73.0","react-native":"0.74.0"}}"#,
        );
        assert!(qualified(&snapshot(p, &mut db)).is_empty());
        put(p, "package.json", PKG);
        for (path,src) in [
            ("DuplicateProvider.java","package com.example; class BluetoothPackage {}
".into()),
            ("Other.kt",KT.replace("BluetoothModule","Other").replace("\"BluetoothManager\"","\"Bluetooth\" + \"Manager\"")),
            ("OtherProvider.kt","package com.example
import com.facebook.react.ReactPackage
import com.facebook.react.bridge.NativeModule
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.uimanager.ViewManager
class OtherProvider : ReactPackage {
 override fun `createNativeModules`(ctx: ReactApplicationContext): List<NativeModule> = listOf(BluetoothModule(ctx))
 override fun createViewManagers(ctx: ReactApplicationContext): List<ViewManager<*, *>> = emptyList()
}
".into()),
        ]{
            put(p,path,&src);assert!(qualified(&snapshot(p,&mut db)).is_empty(),"{path}");
            fs::remove_file(p.join(path)).unwrap();assert_eq!(qualified(&snapshot(p,&mut db)),expected());
        }
    }
}

mod standalone_mobile_candidates {
    use super::*;
    use cg_indexer::route_candidates::{inspect, react_native_source_signal};

    fn declared(framework: &str, path: &str, source: &str) -> BTreeSet<(String, String, String)> {
        let result = inspect(framework, path, source).unwrap();
        assert!(
            result.references.is_empty(),
            "fragment must not publish bindings"
        );
        let mut rows = BTreeSet::new();
        for n in result.nodes {
            assert_eq!(n.file_path, path);
            assert_eq!(
                n.metadata,
                json!({"scope":"syntaxCandidate","framework":framework,"registrationVerified":false})
            );
            assert_eq!(n.start_line, n.end_line);
            let line: Vec<u16> = source
                .lines()
                .nth(n.start_line as usize - 1)
                .unwrap()
                .encode_utf16()
                .collect();
            assert_eq!(
                String::from_utf16(&line[n.start_column as usize..n.end_column as usize]).unwrap(),
                n.name
            );
            let qname = n.qualified_name.strip_prefix(&format!("{path}::")).unwrap();
            assert!(
                rows.insert((n.kind, n.name, qname.to_owned())),
                "duplicate candidate"
            );
        }
        rows
    }

    fn row(kind: &str, name: &str, qname: &str) -> (String, String, String) {
        (kind.into(), name.into(), qname.into())
    }

    #[test]
    fn standalone_fabric_requires_unique_simple_local_interface_for_properties() {
        let sources: BTreeMap<String, String> = serde_json::from_str(FABRIC).unwrap();
        let path = "spec/MyViewNativeComponent.ts";
        let original = &sources[path];
        let component = row("component", "MyView", "MyView");
        let color = row("property", "color", "MyView.color");
        assert_eq!(
            declared("fabric", path, original),
            BTreeSet::from([component.clone(), color.clone()])
        );

        // The extra property is an ordinary declaration with a preceding non-BMP comment.
        let expanded = original.replace(
            "color?: string;",
            "color?: string; /* 😀 */ count: number; ready(): boolean;",
        );
        assert_eq!(
            declared("fabric", path, &expanded),
            BTreeSet::from([
                component.clone(),
                color,
                row("property", "count", "MyView.count")
            ])
        );

        let duplicate_interface = original.replace(
            "export default",
            "export interface NativeProps { extra?: number; }\nexport default",
        );
        let duplicate_property =
            original.replace("color?: string;", "color?: string; color?: string;");
        let generic_argument = original.replace("<NativeProps>", "<Readonly<NativeProps>>");
        let alias_type = original.replace(
            "export interface NativeProps extends ViewProps",
            "export type NativeProps =",
        );
        let no_type_argument = original.replace("<NativeProps>", "");
        for source in [
            duplicate_interface,
            duplicate_property,
            generic_argument,
            alias_type,
            no_type_argument,
        ] {
            assert_eq!(
                declared("fabric", path, &source),
                BTreeSet::from([component.clone()]),
                "{source}"
            );
        }

        let foreign = original.replace("from 'react-native';", "from 'other-lib';");
        assert!(declared("fabric", path, &foreign).is_empty());
        assert!(declared("fabric", "unrelated.swift", "let label = 1").is_empty());
    }

    #[test]
    fn standalone_expo_literal_or_class_qualifier_and_duplicate_declarations() {
        let sources: BTreeMap<String, String> = serde_json::from_str(PAIRED).unwrap();
        for (path, async_decl) in [
            (
                "ios/BatteryModule.swift",
                "AsyncFunction(\"getBatteryLevelAsync\") { () -> Float in return 1.0 }",
            ),
            (
                "android/BatteryModule.kt",
                "AsyncFunction<Float>(\"getBatteryLevelAsync\") { 1.0f }",
            ),
        ] {
            let original = &sources[path];
            assert_eq!(
                declared("expo", path, original),
                BTreeSet::from([row(
                    "method",
                    "getBatteryLevelAsync",
                    "ExpoBattery.getBatteryLevelAsync"
                )])
            );

            let without_name = original.replace("    Name(\"ExpoBattery\")\n", "");
            assert_eq!(
                declared("expo", path, &without_name),
                BTreeSet::from([row(
                    "method",
                    "getBatteryLevelAsync",
                    "BatteryModule.getBatteryLevelAsync"
                )])
            );

            let extra_name = original.replace(
                "Name(\"ExpoBattery\")",
                "Name(\"ExpoBattery\")\n    Name(\"OtherBattery\")",
            );
            let duplicate_method =
                original.replace(async_decl, &format!("{async_decl}\n    {async_decl}"));
            for source in [extra_name, duplicate_method] {
                assert!(declared("expo", path, &source).is_empty(), "{source}");
            }
        }
        // A property and synchronous function are distinct syntax candidates, not a binding.
        let swift = &sources["ios/BatteryModule.swift"];
        let additional = swift.replace(
            "Name(\"ExpoBattery\")",
            "Name(\"ExpoBattery\")\n    Property(\"ready\") { return true }\n    Function(\"level\") { return 1 }",
        );
        assert_eq!(
            declared("expo", "ios/BatteryModule.swift", &additional),
            BTreeSet::from([
                row(
                    "method",
                    "getBatteryLevelAsync",
                    "ExpoBattery.getBatteryLevelAsync"
                ),
                row("property", "ready", "ExpoBattery.ready"),
                row("method", "level", "ExpoBattery.level"),
            ])
        );

        // Scope is explicitly selected syntax; a valid unrelated file does not create registrations.
        assert!(declared("expo", "src/index.ts", "export const Name = 'ExpoBattery';").is_empty());
        assert!(declared("expo", "ios/Unrelated.swift", "public class Unrelated {}").is_empty());
        assert!(declared("expo", "notes.txt", "ExpoBattery").is_empty());
    }

    #[test]
    fn standalone_mobile_public_input_boundaries_and_manifest_signal() {
        for path in [
            "",
            "/spec.ts",
            "src/../spec.ts",
            "src//spec.ts",
            "src\\spec.ts",
            "src:spec.ts",
            "src/./spec.ts",
        ] {
            assert!(inspect("fabric", path, "").is_err(), "{path:?}");
            assert!(react_native_source_signal(path, "").is_err(), "{path:?}");
        }
        let overlong = "x".repeat(4097);
        let oversized = " ".repeat(1024 * 1024 + 1);
        assert!(inspect("expo", &overlong, "").is_err());
        assert!(inspect("expo", "x.swift", &oversized).is_err());
        assert!(react_native_source_signal("x.ts", &oversized).is_err());

        assert!(react_native_source_signal(
            "app/package.json",
            r#"{"dependencies":{"react-native":"^0.73.0"}}"#
        )
        .unwrap());
        for source in [
            "{",
            "[]",
            r#"{"dependencies":{"react-native":null}}"#,
            r#"{"dependencies":{"react-native":"file:../rn"}}"#,
        ] {
            assert!(
                !react_native_source_signal("app/package.json", source).unwrap(),
                "{source}"
            );
        }
        assert!(react_native_source_signal(
            "x.ts",
            "import { TurboModuleRegistry as R } from 'react-native';"
        )
        .unwrap());
        assert!(!react_native_source_signal(
            "x.ts",
            "import { TurboModuleRegistry as R } from 'react-native'; const bad = ("
        )
        .unwrap());
        assert!(!react_native_source_signal("plain.txt", "TurboModuleRegistry").unwrap());
    }
}
