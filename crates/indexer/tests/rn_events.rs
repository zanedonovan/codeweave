use cg_core::{Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
const FILES: [(&str, &str); 5] = [
    (
        "package.json",
        include_str!("fixtures/rn_events/package.json"),
    ),
    (
        "BatteryModule.java",
        include_str!("fixtures/rn_events/BatteryModule.java"),
    ),
    (
        "BatteryPackage.java",
        include_str!("fixtures/rn_events/BatteryPackage.java"),
    ),
    ("Place.m", include_str!("fixtures/rn_events/Place.m")),
    ("App.ts", include_str!("fixtures/rn_events/App.ts")),
];
fn write(root: &Path, p: &str, s: &str) {
    let p = root.join(p);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap()
}
fn edit(root: &Path, p: &str, a: &str, b: &str) {
    let s = fs::read_to_string(root.join(p)).unwrap();
    assert!(s.contains(a));
    write(root, p, &s.replace(a, b));
}
fn seed(root: &Path) {
    for (f, s) in FILES {
        write(root, f, s)
    }
}
fn snapshot(root: &Path, db: &mut Store) -> Snapshot {
    let opt = IndexOptions {
        store_source: false,
        ..Default::default()
    };
    index(db, root, "mobile", &opt).unwrap();
    let s = db.snapshot("mobile").unwrap().unwrap();
    assert!(s.files.iter().all(|f| f.source.is_none()));
    s
}
type Links = BTreeSet<(String, String, String)>;
fn edges(s: &Snapshot) -> Links {
    let nodes = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|r| (&r.id, r))
        .collect::<BTreeMap<_, _>>();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["synthesizedBy"] == "rn-possible-global-event")
        .map(|e| {
            assert_eq!(e.metadata["deliveryVerified"], false);
            assert_eq!(e.metadata["hostActivationVerified"], false);
            assert_eq!(e.metadata["bus"], "global-RCTDeviceEventEmitter");
            assert!(e.metadata["subscriptionAt"]["line"].as_u64().unwrap() > 0);
            (
                nodes[&e.source].name.clone(),
                e.kind.clone(),
                nodes[&e.target].name.clone(),
            )
        })
        .collect()
}
fn row(a: &str, k: &str, b: &str) -> (String, String, String) {
    (a.into(), k.into(), b.into())
}
fn java() -> (String, String, String) {
    row("report", "possible_event_callback", "onBattery")
}
fn ios() -> (String, String, String) {
    row(
        "reportLocation",
        "possible_event_subscription",
        "subscribePlace",
    )
}
#[test]
fn registered_senders_resolve_only_possible_callback_or_subscription_and_refresh() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    let mut db = Store::memory().unwrap();
    let want = Links::from([java(), ios()]);
    assert_eq!(edges(&snapshot(p, &mut db)), want);
    assert_eq!(edges(&snapshot(p, &mut db)), want);
    edit(
        p,
        "BatteryPackage.java",
        "new BatteryModule(ctx)",
        "new OtherModule(ctx)",
    );
    assert_eq!(edges(&snapshot(p, &mut db)), Links::from([ios()]));
    edit(
        p,
        "Place.m",
        "RCT_EXPORT_MODULE(Place)",
        "RCT_EXPORT_MODULE(Other)",
    );
    assert!(edges(&snapshot(p, &mut db)).is_empty());
}
#[test]
fn unresolved_sdk_handle_event_receiver_and_cross_package_do_not_bind() {
    let controls = [
        (
            "App.ts",
            "new Emitter(NativeModules.Battery)",
            "new Emitter(NativeModules.Other)",
            false,
            true,
        ),
        (
            "App.ts",
            "new Emitter(NativeModules.Battery)",
            "new Emitter()",
            false,
            true,
        ),
        (
            "App.ts",
            "from 'react-native'",
            "from 'other-sdk'",
            false,
            false,
        ),
        (
            "App.ts",
            "'batteryTick', onBattery",
            "'otherEvent', onBattery",
            false,
            true,
        ),
        (
            "BatteryModule.java",
            "com.facebook.react.modules.core.DeviceEventManagerModule",
            "example.DeviceEventManagerModule",
            false,
            true,
        ),
        (
            "BatteryPackage.java",
            "import com.facebook.react.ReactPackage",
            "import unrelated.ReactPackage",
            false,
            true,
        ),
        (
            "Place.m",
            "@interface Place : RCTEventEmitter",
            "@interface Place : NSObject",
            true,
            false,
        ),
        (
            "Place.m",
            "[self sendEventWithName",
            "[other sendEventWithName",
            true,
            false,
        ),
        (
            "Place.m",
            "@[@\"placeUpdate\"]",
            "@[@\"wrongEvent\"]",
            true,
            false,
        ),
    ];
    for (file, a, b, j, i) in controls {
        let d = tempfile::tempdir().unwrap();
        seed(d.path());
        edit(d.path(), file, a, b);
        let mut want = Links::new();
        if j {
            want.insert(java());
        }
        if i {
            want.insert(ios());
        }
        assert_eq!(
            edges(&snapshot(d.path(), &mut Store::memory().unwrap())),
            want,
            "{file}: {b}"
        );
    }
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    fs::create_dir(p.join("sub")).unwrap();
    fs::rename(p.join("App.ts"), p.join("sub/App.ts")).unwrap();
    write(p, "sub/package.json", FILES[0].1);
    assert!(edges(&snapshot(p, &mut Store::memory().unwrap())).is_empty());
}
#[test]
fn three_unmodified_spannercg_fixtures_remain_unbound() {
    for raw in [
        include_str!("fixtures/native_mobile/event-java.json"),
        include_str!("fixtures/native_mobile/event-objc.json"),
        include_str!("fixtures/native_mobile/event-wrapper.json"),
    ] {
        let d = tempfile::tempdir().unwrap();
        for (p, s) in serde_json::from_str::<BTreeMap<String, String>>(raw).unwrap() {
            write(d.path(), &p, &s)
        }
        let snap = snapshot(d.path(), &mut Store::memory().unwrap());
        assert!(edges(&snap).is_empty());
        let owners = snap
            .files
            .iter()
            .flat_map(|f| f.nodes.iter().map(|n| (&n.id, &f.path)))
            .collect::<BTreeMap<_, _>>();
        assert!(!snap
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .any(|e| e.kind == "calls" && owners[&e.source] != owners[&e.target]));
    }
}
#[test]
fn destructured_callback_writes_do_not_steal_an_adjacent_subscription() {
    for rewrite in [
        "[onBattery] = [other];",
        "({fn: onBattery} = object);",
        "for (onBattery of iterable) {}",
    ] {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        seed(p);
        edit(
            p,
            "App.ts",
            "function onBattery() {}",
            &format!("function onBattery() {{}}\n{rewrite}"),
        );
        assert_eq!(
            edges(&snapshot(p, &mut Store::memory().unwrap())),
            Links::from([ios()]),
            "{rewrite}"
        );
    }
}
#[test]
fn ambiguous_provider_unmodelled_class_scope_or_high_fanout_is_not_a_proof() {
    for (p,a,b) in [("BatteryPackage.java","implements ReactPackage {","implements ReactPackage { class BatteryModule { BatteryModule(ReactApplicationContext ctx) {} }"),
        ("BatteryPackage.java","implements ReactPackage {","implements ReactPackage { Factory Collections;"),
        ("BatteryModule.java","extends ReactContextBaseJavaModule {","extends ReactContextBaseJavaModule { class DeviceEventManagerModule {}")] {
        let d=tempfile::tempdir().unwrap();seed(d.path());edit(d.path(),p,a,b);
        assert_eq!(edges(&snapshot(d.path(),&mut Store::memory().unwrap())),Links::from([ios()]),"{b}");
    }
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    write(
        p,
        "Duplicate.java",
        &FILES[2].1.replace("BatteryPackage", "Duplicate"),
    );
    assert_eq!(
        edges(&snapshot(p, &mut Store::memory().unwrap())),
        Links::from([ios()])
    );
    fs::remove_file(p.join("Duplicate.java")).unwrap();
    let mut s = fs::read_to_string(p.join("App.ts")).unwrap();
    for i in 0..256 {
        s.push_str(&format!(
            "\nfunction sub{i}() {{}}\nbattery.addListener('batteryTick',sub{i});\n"
        ));
    }
    write(p, "App.ts", &s);
    assert_eq!(
        edges(&snapshot(p, &mut Store::memory().unwrap())),
        Links::from([ios()])
    );
}

#[test]
fn java_registered_emitter_requires_unique_factory_and_source_receiver_not_a_similar_call() {
    for (file, a, b, expected) in [
        (
            "BatteryPackage.java",
            "new BatteryModule(ctx)",
            "new com.example.BatteryModule(ctx)",
            true,
        ),
        (
            "BatteryPackage.java",
            "Collections.singletonList",
            "java.util.Collections.singletonList",
            true,
        ),
        (
            "BatteryPackage.java",
            "Collections.singletonList(new BatteryModule(ctx))",
            "Collections.emptyList()",
            false,
        ),
        (
            "BatteryPackage.java",
            "public final class BatteryPackage implements ReactPackage",
            "public class BatteryPackage<T> implements ReactPackage",
            false,
        ),
        (
            "BatteryPackage.java",
            "import java.util.Collections;",
            "import java.util.*;",
            false,
        ),
        (
            "BatteryPackage.java",
            "new BatteryModule(ctx)",
            "new other.BatteryModule(ctx)",
            false,
        ),
        (
            "BatteryPackage.java",
            "new BatteryModule(ctx)",
            "new BatteryModule(null)",
            false,
        ),
        (
            "BatteryModule.java",
            "getJSModule(DeviceEventManagerModule.RCTDeviceEventEmitter.class)",
            "getJSModule(OtherEmitter.class)",
            false,
        ),
        (
            "BatteryModule.java",
            "getReactApplicationContext().getJSModule",
            "anotherContext.getJSModule",
            false,
        ),
        (
            "BatteryModule.java",
            "emit(\"batteryTick\", null)",
            "emit(dynamicEvent(), null)",
            false,
        ),
        (
            "BatteryModule.java",
            "getReactApplicationContext().getJSModule",
            "this.getReactApplicationContext().getJSModule",
            false,
        ),
    ] {
        let d = tempfile::tempdir().unwrap();
        seed(d.path());
        edit(d.path(), file, a, b);
        let got = edges(&snapshot(d.path(), &mut Store::memory().unwrap()));
        assert_eq!(got.contains(&java()), expected, "{file}: {b}");
        assert!(got.contains(&ios()), "unrelated platform was removed: {b}");
    }
}
#[test]
fn one_hop_private_event_uses_the_registered_receiver_and_true_argument_flow() {
    const S: &str = include_str!("../../../verification/framework22/sdk/BatteryModule.java");
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    write(p, "BatteryModule.java", S);
    let mut db = Store::memory().unwrap();
    let snap = snapshot(p, &mut db);
    let yes = Links::from([java(), ios()]);
    assert_eq!(edges(&snap), yes);
    let forward = snap
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .find(|e| e.metadata.get("helperEmitAt").is_some())
        .unwrap();
    assert_eq!(forward.kind, "possible_event_callback");
    let helper = &forward.metadata["helperEmitAt"];
    assert_eq!(helper["file"], "BatteryModule.java");
    assert_eq!(
        S.lines()
            .nth(helper["line"].as_u64().unwrap() as usize - 1)
            .unwrap()
            .find("ctx.getJSModule"),
        helper["column"].as_u64().map(|n| n as usize)
    );
    for (from, to) in [
        ("private void sendEvent", "public void sendEvent"),
        ("private void sendEvent", "private static void sendEvent"),
        (
            "private void sendEvent",
            "private void sendEvent(java.lang.String k) {}\n  private void sendEvent",
        ),
        (
            "sendEvent(getReactApplicationContext()",
            "other.sendEvent(getReactApplicationContext()",
        ),
        ("sendEvent(getReactApplicationContext()", "sendEvent(null"),
        (
            "java.lang.String event, java.lang.Object data",
            "java.lang.Object event, java.lang.String data",
        ),
        (".emit(event, data)", ".emit(\"otherEvent\", data)"),
        ("ctx.getJSModule", "somewhere.getJSModule"),
        (
            "getJSModule(DeviceEventManagerModule.RCTDeviceEventEmitter.class)",
            "getJSModule(Other.RCTDeviceEventEmitter.class)",
        ),
        (".emit(event, data)", ".emit(data, event)"),
        ("void report()", "void report(String event)"),
    ] {
        let mut v = S.replace(from, to);
        if from == "void report()" {
            v = v.replace("\"batteryTick\", null", "event, null");
        }
        write(p, "BatteryModule.java", &v);
        assert_eq!(
            edges(&snapshot(p, &mut db)),
            Links::from([ios()]),
            "{from}→{to}"
        );
    }
    write(p, "BatteryModule.java", S);
    edit(
        p,
        "BatteryPackage.java",
        "new BatteryModule(ctx)",
        "new Another(ctx)",
    );
    assert_eq!(edges(&snapshot(p, &mut db)), Links::from([ios()]));
    write(p, "BatteryPackage.java", FILES[2].1);
    write(
        p,
        "package.json",
        r#"{"dependencies":{"react-native":"^0.74.0"}}"#,
    );
    assert_eq!(edges(&snapshot(p, &mut db)), Links::from([ios()]));
    write(p, "package.json", FILES[0].1);
    assert_eq!(edges(&snapshot(p, &mut db)), yes);
}
