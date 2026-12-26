//! Public C-family source inspection APIs and the actual published graph must
//! agree on literal include authority. No compilation command is executed.
#![cfg(unix)]
use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{
    cpp_includes::{configuration, source_directives, source_mappings, Search},
    index,
};
use serde_json::{json, Value};
use std::{collections::BTreeSet, fs, path::Path};

const ORIGINAL: &str =
    "#include <iostream>\n#include \"myheader.h\"\n#include \"utils/helpers.hpp\"";
const DIRECT: &str = "#include \"api/local.h\"\n#include <api/common.hpp>\n#include \"api/local.h\"\n#include <global.h>\n";
const NEGATIVE: &str = "#define HEADER \"api/macro.h\"\n#if 0\n#include \"api/conditional.h\"\n#endif\n#include HEADER\n#include \"../outside.h\"\n#include \"api/ordinary.h\"\n";
const CALLERS: [&str; 2] = ["src/main.c", "src/main.cpp"];
const HEADER: &str = "extern int declared(void);\n";

fn put(root: &Path, path: &str, body: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, body).unwrap();
}

fn literal_rows(language: &str, source: &str) -> Vec<(String, bool, u32, u32)> {
    source_directives(language, source)
        .into_iter()
        .map(|r| (r.spelling, r.quoted, r.line, r.column))
        .collect()
}

fn mappings(language: &str, source: &str) -> Value {
    serde_json::to_value(source_mappings(language, source)).unwrap()
}

fn mapping(name: &str, source: &str) -> Value {
    json!({"localName":name,"exportedName":"*","source":source,
        "isDefault":false,"isNamespace":true})
}

#[test]
fn literal_sdk_mapping_preserves_sites_eof_and_declines_nonliteral_authority() {
    // Exact source string from pinned resolution.test.ts:3052, including
    // the final include without a newline. This is a source API test,
    // not a replay of the original Vitest declaration.
    assert_eq!(
        literal_rows("cpp", ORIGINAL),
        vec![
            ("iostream".into(), false, 1, 0),
            ("myheader.h".into(), true, 2, 0),
            ("utils/helpers.hpp".into(), true, 3, 0),
        ]
    );
    let wanted = json!([
        mapping("iostream", "iostream"),
        mapping("myheader", "myheader.h"),
        mapping("helpers", "utils/helpers.hpp")
    ]);
    assert_eq!(mappings("cpp", ORIGINAL), wanted);
    assert_eq!(mappings("cpp", &(ORIGINAL.to_owned() + "\n")), wanted);
    for language in ["c", "cpp"] {
        assert_eq!(
            literal_rows(language, DIRECT),
            vec![
                ("api/local.h".into(), true, 1, 0),
                ("api/common.hpp".into(), false, 2, 0),
                ("api/local.h".into(), true, 3, 0),
                ("global.h".into(), false, 4, 0),
            ]
        );
        assert_eq!(
            mappings(language, DIRECT),
            json!([
                mapping("local", "api/local.h"),
                mapping("common", "api/common.hpp"),
                mapping("local", "api/local.h"),
                mapping("global", "global.h")
            ])
        );
        // All preprocessing syntax here is ordinary C/C++. The SDK
        // does not evaluate conditions, expand macros, or claim a
        // parent-relative include as a bounded ordinary literal.
        assert_eq!(
            literal_rows(language, NEGATIVE),
            vec![("api/ordinary.h".into(), true, 7, 0)]
        );
        assert_eq!(
            mappings(language, NEGATIVE),
            json!([mapping("ordinary", "api/ordinary.h")])
        );
        assert!(source_directives(language, "#include \"unterminated\n").is_empty());
    }
    assert!(source_directives("typescript", DIRECT).is_empty());
}

fn publish(st: &mut Store, root: &Path) -> Snapshot {
    index(st, root, "r", &Default::default()).unwrap();
    st.snapshot("r").unwrap().unwrap()
}

fn source_rows(st: &Store, path: &str) -> GraphFile {
    st.raw_cache("r")
        .unwrap()
        .into_iter()
        .map(|(_, f)| f)
        .find(|f| f.path == path)
        .unwrap()
}

type Link = (String, String, u32, u32);

fn published_links(s: &Snapshot) -> Vec<Link> {
    let mut rows = vec![];
    for f in &s.files {
        for e in &f.edges {
            if !matches!(
                e.metadata["basis"].as_str(),
                Some("c-family-literal-sibling-header" | "c-family-tu-header")
            ) {
                continue;
            }
            assert_eq!(e.source, format!("file:{}", f.path));
            assert_eq!(e.kind, "imports");
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.metadata["runtimeVerified"], false);
            let target = e.target.strip_prefix("file:").unwrap();
            assert!(s.files.iter().any(|g| g.path == target && g.nodes.iter().any(|n| n.id == e.target && n.kind == "file")));
            rows.push((f.path.clone(), target.into(), e.line.unwrap(), e.column.unwrap()));
        }
    }
    rows.sort();
    rows
}

fn expected_links(local: &str, common: &str) -> Vec<Link> {
    let mut out = vec![];
    for source in CALLERS {
        for (target, line) in [(local, 1), (common, 2), (local, 3), ("global.h", 4)] {
            out.push((source.into(), target.into(), line, 0));
        }
    }
    out.sort();
    out
}

fn impact_sites(st: &Store, target: &str) -> Vec<Link> {
    let id = format!("file:{target}");
    let v = st
        .query(Some("r"), "impact", &json!({"symbol":id,"file":target,"depth":1}))
        .unwrap();
    assert_eq!(v["root"]["id"], id, "{v}");
    assert_eq!(v["truncated"], false, "{v}");
    let mut rows = vec![];
    for e in v["edges"].as_array().unwrap() {
        let Some(from) = e["from"]["id"].as_str().and_then(|s| s.strip_prefix("file:")) else {
            continue;
        };
        if !CALLERS.contains(&from) || e["kind"] != "imports" || e["to"]["id"] != id {
            continue;
        }
        assert_eq!(e["from"]["repo"], "r");
        assert_eq!(e["to"]["repo"], "r");
        assert_eq!(e["provenance"], "heuristic");
        rows.push((from.into(), target.into(),
            u32::try_from(e["line"].as_u64().unwrap()).unwrap(),
            u32::try_from(e["column"].as_u64().unwrap()).unwrap()));
    }
    rows.sort();
    rows
}

fn graph_and_sdk(
    st: &Store,
    root: &Path,
    snapshot: &Snapshot,
    local: &str,
    common: &str,
    inventory: &BTreeSet<String>,
) {
    let config = configuration(root).unwrap();
    assert_eq!(config.declared_roots(), BTreeSet::from(["", "inc"]));
    // The logical helper receives a complete explicit inventory instead of
    // reading arbitrary paths. Duplicate -I and the root alias don't change
    // search precedence. Both candidate APIs and actual graph must agree.
    let dirs = ["inc", "inc", ".", ""].map(str::to_owned);
    let search = Search::from_normal(&dirs).unwrap();
    for file in CALLERS {
        for (spelling, quoted, target) in [
            ("api/local.h", true, local),
            ("api/common.hpp", false, common),
            ("global.h", false, "global.h"),
        ] {
            assert_eq!(
                search.in_inventory(file, spelling, quoted, inventory).as_deref(),
                Some(target), "{file}: {spelling}"
            );
        }
        assert!(search.in_inventory(file, "missing.h", true, inventory).is_none());
        assert!(search.in_inventory(file, "../outside.h", true, inventory).is_none());
        let raw = source_rows(st, file);
        let mut sites: Vec<_> = raw.references.iter().filter(|r| r.reference_kind == "imports")
            .map(|r| (r.reference_name.as_str(), r.line, r.column, r.from_node_id.as_str()))
            .collect();
        sites.sort_by_key(|r| r.1);
        let owner = format!("file:{file}");
        assert_eq!(sites, vec![
            ("api/local.h", 1, 0, owner.as_str()),
            ("api/common.hpp", 2, 0, owner.as_str()),
            ("api/local.h", 3, 0, owner.as_str()),
            ("global.h", 4, 0, owner.as_str()),
        ]);
    }
    assert!(Search::from_normal(&["../outside".into()]).is_none());
    assert!(search.in_inventory("../src/main.c", "global.h", false, inventory).is_none());
    let expected = expected_links(local, common);
    assert_eq!(published_links(snapshot), expected);
    // Exact same-name header decoys must have no linked caller. Preserve
    // repeated sites in public Impact, not just distinct endpoint IDs.
    for target in inventory {
        let wanted = expected.iter().filter(|e| &e.1 == target).cloned().collect::<Vec<_>>();
        assert_eq!(impact_sites(st, target), wanted, "{target}");
    }
}

#[test]
fn explicit_cpp_include_sdk_matches_published_graph_and_warm_header_fallback() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    put(&root, CALLERS[0], &(DIRECT.to_owned() + "int c_entry(void){return 1;}\n"));
    put(&root, CALLERS[1], &(DIRECT.to_owned() + "int cpp_entry(){return 2;}\n"));
    // Both .c and .cpp can include these ordinary declaration-only headers.
    // The angle include must skip the sibling lookalike; the quoted include
    // must use the sibling before inc. Root is an explicit final -I entry.
    let mut inventory = [
        "src/api/local.h", "inc/api/local.h", "src/api/common.hpp",
        "inc/api/common.hpp", "api/common.hpp", "global.h",
    ].map(str::to_owned).into_iter().collect::<BTreeSet<_>>();
    for file in &inventory {
        put(&root, file, HEADER);
    }
    let commands = json!([
        {"directory":root,"file":CALLERS[0],"arguments":["cc","-Iinc","-Iinc","-I.","-c",CALLERS[0]]},
        {"directory":root,"file":CALLERS[1],"arguments":["c++","-Iinc","-Iinc","-I.","-c",CALLERS[1]]}
    ]);
    put(&root, "compile_commands.json", &commands.to_string());
    let mut st = Store::memory().unwrap();
    let initial = publish(&mut st, &root);
    graph_and_sdk(&st, &root, &initial, "src/api/local.h", "inc/api/common.hpp", &inventory);
    let raw = CALLERS.map(|p| source_rows(&st, p));
    let before = index(&mut st, &root, "r", &Default::default()).unwrap();
    assert!(!before.published && before.extracted == 0);
    assert_eq!(st.snapshot("r").unwrap().unwrap(), initial);

    // Remove only the first declared angle candidate. The explicit root
    // candidate now becomes the exact fallback; the sibling remains a decoy.
    let removed = "inc/api/common.hpp";
    fs::remove_file(root.join(removed)).unwrap();
    assert!(inventory.remove(removed));
    let warm = publish(&mut st, &root);
    assert_ne!(warm.revision, initial.revision);
    graph_and_sdk(&st, &root, &warm, "src/api/local.h", "api/common.hpp", &inventory);
    assert_eq!(CALLERS.map(|p| source_rows(&st, p)), raw);
    assert_eq!(publish(&mut Store::memory().unwrap(), &root), warm);

    put(&root, removed, HEADER);
    assert!(inventory.insert(removed.into()));
    let restored = publish(&mut st, &root);
    assert_eq!(restored, initial);
    graph_and_sdk(&st, &root, &restored, "src/api/local.h", "inc/api/common.hpp", &inventory);
    assert_eq!(CALLERS.map(|p| source_rows(&st, p)), raw);
    assert_eq!(publish(&mut Store::memory().unwrap(), &root), restored);
    let after = index(&mut st, &root, "r", &Default::default()).unwrap();
    assert!(!after.published && after.extracted == 0);
    assert_eq!(st.snapshot("r").unwrap().unwrap(), restored);
}

#[test]
fn conditional_macro_and_parent_relative_directives_do_not_gain_literal_header_authority() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    for (path, tail) in [("src/main.c", "int c_entry(void){return 1;}\n"),
                         ("src/main.cpp", "int cpp_entry(){return 2;}\n")] {
        put(&root, path, &(NEGATIVE.to_owned() + tail));
    }
    for path in ["src/api/conditional.h", "src/api/macro.h", "outside.h", "src/api/ordinary.h"] {
        put(&root, path, HEADER);
    }
    let mut st = Store::memory().unwrap();
    let snapshot = publish(&mut st, &root);
    let mut expected: Vec<Link> = CALLERS.map(|file| (file.into(), "src/api/ordinary.h".into(), 7, 0)).to_vec();
    expected.sort();
    assert_eq!(published_links(&snapshot), expected);
    assert_eq!(impact_sites(&st, "src/api/ordinary.h"), expected);
    for decoy in ["src/api/conditional.h", "src/api/macro.h", "outside.h"] {
        assert!(impact_sites(&st, decoy).is_empty(), "{decoy}");
    }
    // Preserve lexical observations. No promise that a raw site is a
    // compiler-selected include, and no fabricated raw observation for the macro.
    for path in CALLERS {
        let raw = source_rows(&st, path);
        assert!(raw.references.iter().any(|r| r.reference_kind == "imports"
            && r.reference_name == "api/ordinary.h" && (r.line, r.column) == (7, 0)));
    }
}
