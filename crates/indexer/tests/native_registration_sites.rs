use cg_core::{GraphFile, Node, Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use std::collections::{BTreeMap, BTreeSet};
use std::{fs, path::Path};
const EXPO: &str = include_str!("fixtures/native_mobile/expo-platforms.json");
const LEGACY: &str = include_str!("fixtures/native_mobile/rn-legacy.json");
const KT: &str = "android/BatteryModule.kt";
const OBJC: &str = "RNThing.m";
const EXPO_NAME: &str = "getBatteryLevelAsync";
const RN_NAME: &str = "uniquePingMethod";
fn seed(p: &Path, fixture: &str) {
    for (name, src) in serde_json::from_str::<BTreeMap<String, String>>(fixture).unwrap() {
        write(p, &name, &src);
    }
}
fn write(p: &Path, name: &str, src: &str) {
    let file = p.join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, src).unwrap();
}
fn edit(p: &Path, path: &str, a: &str, b: &str) {
    let s = fs::read_to_string(p.join(path)).unwrap();
    assert!(s.contains(a));
    write(p, path, &s.replace(a, b));
}
fn snapshot(p: &Path, st: &mut Store) -> Snapshot {
    index(
        st,
        p,
        "r",
        &IndexOptions {
            store_source: false,
            ..Default::default()
        },
    )
    .unwrap();
    let s = st.snapshot("r").unwrap().unwrap();
    assert!(s.files.iter().all(|f| f.source.is_none()));
    s
}
fn candidates(s: &Snapshot) -> Vec<&Node> {
    s.files
        .iter()
        .flat_map(|f| &f.nodes)
        .filter(|n| n.kind == "native_registration_site")
        .collect()
}
fn original(fixture: &str) -> (tempfile::TempDir, Store, Snapshot) {
    let d = tempfile::tempdir().unwrap();
    seed(d.path(), fixture);
    let mut st = Store::memory().unwrap();
    let s = snapshot(d.path(), &mut st);
    (d, st, s)
}
fn has_method(f: &GraphFile, name: &str) -> bool {
    f.nodes.iter().any(|n| n.kind == "method" && n.name == name)
}
fn assert_candidate(s: &Snapshot, p: &str, name: &str, syntax: &str, line: u32, col: u32) {
    let cs = candidates(s);
    assert_eq!(cs.len(), 1, "{cs:?}");
    let n = cs[0];
    assert_eq!(
        (
            &n.file_path,
            &n.name,
            n.start_line,
            n.end_line,
            n.start_column,
            n.end_column
        ),
        (
            &p.to_string(),
            &name.to_string(),
            line,
            line,
            col,
            col + name.encode_utf16().count() as u32
        )
    );
    assert_eq!(n.metadata["synthesizedBy"], "native-registration-syntax");
    assert_eq!(n.metadata["syntax"], syntax);
    assert_eq!(n.metadata["registrationVerified"], false);
    assert_eq!(n.metadata["isExported"], false);
    assert_eq!(n.metadata["callable"], false);
    let f = s.files.iter().find(|f| f.path == p).unwrap();
    assert!(!has_method(f, name));
    let all = s
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.source == n.id || e.target == n.id)
        .collect::<Vec<_>>();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].kind, "contains");
    assert_eq!(all[0].target, n.id);
}
#[test]
fn raw_site_is_searchable_but_not_callable_and_complete_sdk_binding_replaces_it() {
    for (fixture, path, name, syntax, line, col) in [
        (EXPO, KT, EXPO_NAME, "AsyncFunction", 5, 26),
        (LEGACY, OBJC, RN_NAME, "RCT_EXPORT_METHOD", 3, 18),
    ] {
        let (d, mut store, s) = original(fixture);
        assert_candidate(&s, path, name, syntax, line, col);
        let warm = snapshot(d.path(), &mut store);
        assert_eq!(candidates(&s), candidates(&warm));
        let p = d.path().join(path);
        let org = fs::read_to_string(&p).unwrap();
        let prefix = if fixture == EXPO {
            "import expo.modules.kotlin.modules.ModuleDefinition\n"
        } else {
            "#import <React/RCTBridgeModule.h>\n"
        };
        fs::write(&p, format!("{prefix}{org}")).unwrap();
        let fixed = snapshot(d.path(), &mut store);
        assert!(candidates(&fixed).is_empty());
        assert!(has_method(
            fixed.files.iter().find(|f| f.path == path).unwrap(),
            name
        ));
        fs::write(&p, &org).unwrap();
        let restored = snapshot(d.path(), &mut store);
        assert_candidate(&restored, path, name, syntax, line, col);
        write(d.path(), "package.json", "{}");
        let unrelated = snapshot(d.path(), &mut store);
        assert!(candidates(&unrelated).is_empty());
    }
}
#[test]
fn counterfeit_shape_or_ambiguous_names_do_not_become_sites() {
    for (fixture,path,prior,after) in [
  (EXPO,KT,"AsyncFunction<Float>(\"getBatteryLevelAsync\")","AsyncFunction<Float>(dynamicName)"),
  (EXPO,KT,"AsyncFunction<Float>(\"getBatteryLevelAsync\")","AsyncFunction(\"getBatteryLevelAsync\")"),
  (EXPO,KT,"    AsyncFunction<Float>","    // AsyncFunction<Float>"),
  (EXPO,KT,"    AsyncFunction<Float>(\"getBatteryLevelAsync\") { 1.0f }","    wrapper { AsyncFunction<Float>(\"getBatteryLevelAsync\") { 1.0f } }"),
  (EXPO,KT,"import expo.modules.kotlin.modules.Module","import other.ModuleDefinition\nimport expo.modules.kotlin.modules.Module"),
  (EXPO,KT,"class BatteryModule", "fun AsyncFunction() {}\nclass BatteryModule"),
  (LEGACY,OBJC,"RCT_EXPORT_METHOD(uniquePingMethod:(RCTResponseSenderBlock)cb) {}","//RCT_EXPORT_METHOD(uniquePingMethod:(RCTResponseSenderBlock)cb) {}"),
  (LEGACY,OBJC,"RCT_EXPORT_METHOD(uniquePingMethod:(RCTResponseSenderBlock)cb) {}","- (void)notAMacro { NSLog(@\"RCT_EXPORT_METHOD(uniquePingMethod)\"); }"),
  (LEGACY,OBJC,"RCT_EXPORT_METHOD(uniquePingMethod:(RCTResponseSenderBlock)cb) {}","RCT_EXPORT_METHOD(uniquePingMethod:(RCTResponseSenderBlock)cb) {}\nRCT_EXPORT_METHOD(uniquePingMethod:(RCTResponseSenderBlock)cb) {}"),
  (LEGACY,OBJC,"RCT_EXPORT_MODULE()","#if FOO\nRCT_EXPORT_MODULE()\n#endif"),
 ]{
  let d=tempfile::tempdir().unwrap();seed(d.path(),fixture);edit(d.path(),path,prior,after);
  let s=snapshot(d.path(),&mut Store::memory().unwrap());assert!(candidates(&s).is_empty(),"{after}");
 }
}
#[test]
fn lexical_candidates_never_resolve_value_references_or_cross_file_calls() {
    let (d, mut st, _) = original(EXPO);
    let p = d.path();
    edit(
        p,
        KT,
        "class BatteryModule",
        "fun stray() = getBatteryLevelAsync\nclass BatteryModule",
    );
    let s = snapshot(p, &mut st);
    let cs = candidates(&s);
    assert_eq!(cs.len(), 1);
    let ids = cs.iter().map(|n| n.id.as_str()).collect::<BTreeSet<_>>();
    let es = s
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| ids.contains(e.target.as_str()))
        .map(|e| e.kind.as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(es, BTreeSet::from(["contains"]));
}
#[test]
fn shadowed_builder_or_excessive_tentative_group_abstains() {
    let (d, mut st, _) = original(EXPO);
    edit(
        d.path(),
        KT,
        "class BatteryModule",
        "val ModuleDefinition = spoof\nclass BatteryModule",
    );
    assert!(candidates(&snapshot(d.path(), &mut st)).is_empty());
    let (d, mut st, _) = original(EXPO);
    let many = (0..257)
        .map(|i| format!("    AsyncFunction<Float>(\"f{i}\") {{ 0.0f }}\n"))
        .collect::<String>();
    edit(
        d.path(),
        KT,
        "    AsyncFunction<Float>(\"getBatteryLevelAsync\") { 1.0f }",
        &many,
    );
    assert!(candidates(&snapshot(d.path(), &mut st)).is_empty());
}
#[test]
fn char_literals_parameters_typealiases_and_objects_are_not_registration_evidence() {
    for (old, new) in [
        ("Name(\"ExpoBattery\")", "Name('A')"),
        (
            "AsyncFunction<Float>(\"getBatteryLevelAsync\")",
            "AsyncFunction<Float>('x')",
        ),
        (
            "class BatteryModule",
            "typealias ModuleDefinition = Fake\nclass BatteryModule",
        ),
        (
            "class BatteryModule",
            "object AsyncFunction {}\nclass BatteryModule",
        ),
        ("fun definition()", "fun definition(AsyncFunction: Fn)"),
    ] {
        let d = tempfile::tempdir().unwrap();
        seed(d.path(), EXPO);
        edit(d.path(), KT, old, new);
        assert!(
            candidates(&snapshot(d.path(), &mut Store::memory().unwrap())).is_empty(),
            "{new}"
        );
    }
}
#[test]
fn original_objc_selector_columns_use_utf16_and_exact_scip_document_owns_it() {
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
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("repo");
    fs::create_dir(&p).unwrap();
    seed(&p, LEGACY);
    edit(&p, OBJC, "RCT_EXPORT_METHOD(", "/*🎵*/ RCT_EXPORT_METHOD(");
    let mut store = Store::memory().unwrap();
    let s = snapshot(&p, &mut store);
    assert_candidate(&s, OBJC, RN_NAME, "RCT_EXPORT_METHOD", 3, 25);
    let scip = d.path().join("source.scip");
    fs::write(
        &scip,
        Idx {
            docs: vec![Doc {
                path: OBJC.into(),
                text: fs::read_to_string(p.join(OBJC)).unwrap(),
                encoding: 1,
            }],
        }
        .encode_to_vec(),
    )
    .unwrap();
    index(
        &mut store,
        &p,
        "r",
        &IndexOptions {
            scip: vec![scip],
            store_source: false,
            ..Default::default()
        },
    )
    .unwrap();
    let s = store.snapshot("r").unwrap().unwrap();
    assert!(candidates(&s).is_empty());
    assert!(s
        .files
        .iter()
        .find(|f| f.path == OBJC)
        .unwrap()
        .nodes
        .iter()
        .any(|n| n.metadata.get("scipDocumentHash").is_some()));
}
