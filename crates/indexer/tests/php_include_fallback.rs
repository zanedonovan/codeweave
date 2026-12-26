//! Source-only PHP possible script-directory targets; no PHP runtime execution.
#![cfg(unix)]
use cg_core::{Edge, GraphFile, Snapshot, Store};
use cg_indexer::{IndexOptions, index};
use serde_json::json;
use std::{fs, io::Write, os::unix::fs::MetadataExt, path::Path};
const KIND: &str = "possible_php_include_source_target";
const SOURCE: &str = "src/page.php";
const TARGET: &str = "src/lib.php";
const ENTRY: &str = "<?php\nrequire 'lib.php';\n";
const BODY: &str = "<?php\nfunction helper() { return 1; }\n";
fn put(root: &Path, path: &str, body: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}
fn snap(st: &mut Store, root: &Path) -> Snapshot {
    index(st, root, "r", &Default::default()).unwrap();
    st.snapshot("r").unwrap().unwrap()
}
fn file<'a>(s: &'a Snapshot, p: &str) -> &'a GraphFile {
    s.files.iter().find(|f| f.path == p).unwrap()
}
fn hints(s: &Snapshot) -> Vec<&Edge> {
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.kind == KIND)
        .collect()
}
fn seed(root: &Path) {
    put(root, SOURCE, ENTRY);
    put(root, TARGET, BODY);
}
fn exact(st: &Store, s: &Snapshot, source: &str, target: &str, literal: &str, line: u32, col: u32) {
    let raw = st.raw_cache("r").unwrap();
    let raw = &raw.iter().find(|(_, f)| f.path == source).unwrap().1;
    let r = raw
        .references
        .iter()
        .find(|r| r.reference_kind == "imports" && r.reference_name == literal)
        .unwrap();
    assert_eq!(
        (r.from_node_id.as_str(), r.line, r.column),
        (format!("file:{source}").as_str(), line, col)
    );
    assert!(r.candidates.is_empty() && r.scip_symbol.is_none());
    let published = file(s, source);
    assert_eq!(published.references, raw.references);
    assert_eq!(published.nodes, raw.nodes);
    assert!(published.source.is_none());
    let matching: Vec<_> = hints(s)
        .into_iter()
        .filter(|e| e.source == r.from_node_id)
        .collect();
    let [e] = matching.as_slice() else {
        panic!("expected exactly one possible PHP target: {matching:?}")
    };
    assert_eq!(
        (
            e.source.as_str(),
            e.target.as_str(),
            e.provenance.as_str(),
            e.line,
            e.column
        ),
        (
            r.from_node_id.as_str(),
            format!("file:{target}").as_str(),
            "heuristic",
            Some(line),
            Some(col)
        )
    );
    assert_eq!(
        e.metadata,
        json!({"basis":"php-script-dir-fallback-candidate","runtimeVerified":false,"includePathVerified":false})
    );
    assert!(
        !published
            .edges
            .iter()
            .any(|e| e.target == format!("file:{target}") && e.kind == "imports")
    );
    let view = st
        .query(Some("r"), "node", &json!({"file":target,"symbols":true}))
        .unwrap();
    assert_eq!(view["localDependentFiles"], json!([]));
    assert_eq!(view["possibleLocalDependentFiles"], json!([source]));
    assert_eq!(view["possibleDependentFilesTruncated"], false);
    let impact = st
        .query(
            Some("r"),
            "impact",
            &json!({"symbol":format!("file:{target}"),"file":target,"depth":1}),
        )
        .unwrap();
    assert_eq!(impact["root"]["id"], format!("file:{target}"));
    assert!(
        impact["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["kind"] == KIND && x["line"] == line && x["column"] == col)
    );
    let callers = st
        .query(
            Some("r"),
            "callers",
            &json!({"symbol":format!("file:{target}"),"file":target}),
        )
        .unwrap();
    assert!(
        callers["edges"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["kind"] != KIND)
    );
    let g = st.read_view().unwrap().local_graph("r").unwrap();
    let context = g.inspect("context", &json!({"id":r.from_node_id})).unwrap();
    assert!(
        context["outgoingRefs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["edge"]["kind"] == KIND)
    );
    assert!(
        context["imports"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["id"] != format!("file:{target}"))
    );
    let deps = g.inspect("dependencies", &json!({"path":source})).unwrap();
    assert_eq!(deps["files"], json!([]));
    assert_eq!(deps["possibleFiles"], json!([target]));
    let deps = g.inspect("dependents", &json!({"path":target})).unwrap();
    assert_eq!(deps["files"], json!([]));
    assert_eq!(deps["possibleFiles"], json!([source]));
    let affected = st
        .query(
            Some("r"),
            "affected",
            &json!({"files":[target],"depth":1,"filter":source}),
        )
        .unwrap();
    assert_eq!(affected["totalDependentsTraversed"], 0);
}
#[test]
fn exact_nested_and_root_candidates_have_explicit_separate_public_meaning() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    seed(root);
    put(root, "index.php", "<?php\nrequire \"inc/db.php\";\n");
    put(root, "inc/db.php", BODY);
    put(root, "app/page.php", "<?php\nrequire 'inc/other.php';\n");
    put(root, "lib/inc/other.php", BODY);
    let mut st = Store::memory().unwrap();
    let first = snap(&mut st, root);
    assert_eq!(hints(&first).len(), 2);
    exact(&st, &first, SOURCE, TARGET, "lib.php", 2, 0);
    exact(&st, &first, "index.php", "inc/db.php", "inc/db.php", 2, 0);
    assert_eq!(first, snap(&mut Store::memory().unwrap(), root));
    assert!(
        !index(&mut st, root, "r", &Default::default())
            .unwrap()
            .published
    );
    put(
        root,
        TARGET,
        "<?php\nrequire 'page.php';\nfunction helper() { return 1; }\n",
    );
    let reciprocal = snap(&mut st, root);
    assert_eq!(hints(&reciprocal).len(), 3);
    let g = st.read_view().unwrap().local_graph("r").unwrap();
    assert_eq!(
        g.inspect("cycles", &json!({})).unwrap()["cycles"],
        json!([])
    );
    let deps = g.inspect("dependencies", &json!({"path":TARGET})).unwrap();
    assert_eq!(deps["files"], json!([]));
    assert_eq!(deps["possibleFiles"], json!([SOURCE]));
    put(root, TARGET, BODY);
    assert_eq!(snap(&mut st, root), first);
}
#[test]
fn hidden_competing_root_casefold_and_unsafe_paths_retract_and_restore() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    seed(root);
    put(root, "spannercg.json", r#"{"exclude":["/lib.php"]}"#);
    let mut st = Store::memory().unwrap();
    let first = snap(&mut st, root);
    exact(&st, &first, SOURCE, TARGET, "lib.php", 2, 0);
    let raw = st.raw_cache("r").unwrap();
    put(root, "lib.php", BODY);
    let rejected = snap(&mut st, root);
    assert!(hints(&rejected).is_empty());
    assert!(!rejected.files.iter().any(|f| f.path == "lib.php"));
    assert_eq!(st.raw_cache("r").unwrap(), raw);
    assert_ne!(first.revision, rejected.revision);
    assert_eq!(rejected, snap(&mut Store::memory().unwrap(), root));
    fs::remove_file(root.join("lib.php")).unwrap();
    assert_eq!(snap(&mut st, root), first);
    // Distinct spellings may alias on a case-insensitive volume. Exclusive
    // creation is essential: fs::write would overwrite the real target.
    let same_entry = |a: &str, b: &str| {
        let a = fs::symlink_metadata(root.join(a)).unwrap();
        let b = fs::symlink_metadata(root.join(b)).unwrap();
        assert_eq!((a.dev(), a.ino()), (b.dev(), b.ino()));
    };
    let has_exact_name = |dir: &str, name: &str| {
        fs::read_dir(root.join(dir))
            .unwrap()
            .any(|entry| entry.unwrap().file_name() == name)
    };
    match fs::create_dir(root.join("SRC")) {
        Ok(()) => {
            assert!(has_exact_name("", "SRC") && has_exact_name("", "src"));
            assert!(hints(&snap(&mut st, root)).is_empty());
            fs::remove_dir(root.join("SRC")).unwrap();
        }
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
            same_entry("SRC", "src");
            assert!(has_exact_name("", "src") && !has_exact_name("", "SRC"));
        }
        Err(err) => panic!("create case-distinct directory: {err}"),
    }
    assert_eq!(snap(&mut st, root), first);
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(root.join("src/Lib.php"))
    {
        Ok(mut sibling) => {
            sibling.write_all(BODY.as_bytes()).unwrap();
            drop(sibling);
            assert!(has_exact_name("src", "Lib.php") && has_exact_name("src", "lib.php"));
            assert!(hints(&snap(&mut st, root)).is_empty());
            fs::remove_file(root.join("src/Lib.php")).unwrap();
        }
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
            same_entry("src/Lib.php", TARGET);
            assert!(has_exact_name("src", "lib.php") && !has_exact_name("src", "Lib.php"));
        }
        Err(err) => panic!("create case-distinct file: {err}"),
    }
    assert_eq!(snap(&mut st, root), first);

    // Every filesystem must also exercise a genuinely different physical
    // spelling: a two-step rename avoids case-only rename semantics.
    let spare = root.join("src/case-probe.php");
    assert!(!spare.exists());
    fs::rename(root.join(TARGET), &spare).unwrap();
    fs::rename(&spare, root.join("src/Lib.php")).unwrap();
    assert!(has_exact_name("src", "Lib.php") && !has_exact_name("src", "lib.php"));
    let mismatch = snap(&mut st, root);
    assert!(hints(&mismatch).is_empty());
    assert_eq!(
        file(&mismatch, SOURCE).references,
        file(&first, SOURCE).references
    );
    assert_eq!(mismatch, snap(&mut Store::memory().unwrap(), root));
    fs::rename(root.join("src/Lib.php"), &spare).unwrap();
    fs::rename(&spare, root.join(TARGET)).unwrap();
    assert_eq!(snap(&mut st, root), first);
    std::os::unix::fs::symlink(TARGET, root.join("lib.php")).unwrap();
    assert!(hints(&snap(&mut st, root)).is_empty());
    fs::remove_file(root.join("lib.php")).unwrap();
    assert_eq!(snap(&mut st, root), first);
    fs::hard_link(root.join(TARGET), root.join("lib.php")).unwrap();
    assert!(hints(&snap(&mut st, root)).is_empty());
    fs::remove_file(root.join("lib.php")).unwrap();
    assert_eq!(snap(&mut st, root), first);
    fs::rename(root.join(TARGET), root.join("src/old.php")).unwrap();
    std::os::unix::fs::symlink("old.php", root.join(TARGET)).unwrap();
    assert!(hints(&snap(&mut st, root)).is_empty());
    fs::remove_file(root.join(TARGET)).unwrap();
    fs::rename(root.join("src/old.php"), root.join(TARGET)).unwrap();
    assert_eq!(snap(&mut st, root), first);
    let view = st
        .read_view()
        .unwrap()
        .local_graph("r")
        .unwrap()
        .inspect("cycles", &json!({}))
        .unwrap();
    assert_eq!(view["cycles"], json!([]));
    assert!(
        !index(&mut st, root, "r", &Default::default())
            .unwrap()
            .published
    );
}
#[test]
fn fallback_abstains_for_dynamic_nested_mutators_omission_and_callback_authority() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    seed(root);
    let mut st = Store::memory().unwrap();
    let first = snap(&mut st, root);
    assert_eq!(hints(&first).len(), 1);
    for body in [
        "<?php\nrequire './lib.php';\n",
        "<?php\nrequire '../lib.php';\n",
        "<?php\nrequire '/lib.php';\n",
        "<?php\nrequire 'phar://lib.php';\n",
        "<?php\nrequire 'page.php';\n",
        "<?php\nrequire $path;\n",
        "<?php\nrequire \"$path/lib.php\";\n",
        "<?php\nif ($ready) { require 'lib.php'; }\n",
        "<?php\nfunction f() { require 'lib.php'; }\n",
        "<?php\nset_include_path('elsewhere');\nrequire 'lib.php';\n",
        "<?php\nchdir('elsewhere');\nrequire 'lib.php';\n",
        "<?php\nini_set('include_path','elsewhere');\nrequire 'lib.php';\n",
    ] {
        put(root, SOURCE, body);
        assert!(hints(&snap(&mut st, root)).is_empty(), "{body}");
    }
    put(root, SOURCE, ENTRY);
    assert_eq!(snap(&mut st, root), first);
    put(root, "spannercg.json", r#"{"exclude":["src/lib.php"]}"#);
    let omitted = snap(&mut st, root);
    assert!(hints(&omitted).is_empty());
    assert!(!omitted.files.iter().any(|f| f.path == TARGET));
    fs::remove_file(root.join("spannercg.json")).unwrap();
    assert_eq!(snap(&mut st, root), first);
    const MAIN: &str = include_str!("fixtures/php_sort_family/app/main.php");
    const HANDLERS: &str = include_str!("fixtures/php_sort_family/app/handlers.php");
    put(root, "app/main.php", MAIN);
    put(root, "app/handlers.php", HANDLERS);
    let anchored = snap(&mut st, root);
    assert!(
        file(&anchored, "app/main.php")
            .edges
            .iter()
            .any(|e| e.kind == "imports" && e.metadata["basis"] == "php-dir-literal")
    );
    assert_eq!(
        file(&anchored, "app/main.php")
            .edges
            .iter()
            .filter(|e| e.metadata["fnRef"] == true)
            .count(),
        3
    );
    let fallback = MAIN.replace("__DIR__ . '/handlers.php'", "'handlers.php'");
    assert_ne!(fallback, MAIN);
    put(root, "app/main.php", &fallback);
    let candidate = snap(&mut st, root);
    assert!(
        hints(&candidate)
            .iter()
            .any(|e| e.source == "file:app/main.php" && e.target == "file:app/handlers.php")
    );
    assert!(
        !file(&candidate, "app/main.php")
            .edges
            .iter()
            .any(
                |e| e.target == "file:app/handlers.php" && e.kind == "imports"
                    || e.metadata["fnRef"] == true
            )
    );
    assert_eq!(candidate, snap(&mut Store::memory().unwrap(), root));
}
#[test]
fn compiler_covered_endpoints_abstain_without_replacing_authoritative_snapshot() {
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
    struct Scip {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("repo");
    fs::create_dir(&root).unwrap();
    seed(&root);
    for (p, body) in [(SOURCE, ENTRY), (TARGET, BODY)] {
        let mut st = Store::memory().unwrap();
        let base = snap(&mut st, &root);
        assert_eq!(hints(&base).len(), 1);
        let artifact = d.path().join("synthetic.scip");
        fs::write(
            &artifact,
            Scip {
                docs: vec![Doc {
                    path: p.into(),
                    text: body.into(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        index(
            &mut st,
            &root,
            "r",
            &IndexOptions {
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        let covered = st.snapshot("r").unwrap().unwrap();
        assert!(covered.revision.starts_with("cg1-scip:"));
        assert!(hints(&covered).is_empty());
        assert!(index(&mut st, &root, "r", &Default::default()).is_err());
        assert_eq!(st.snapshot("r").unwrap().unwrap(), covered);
        index(
            &mut st,
            &root,
            "r",
            &IndexOptions {
                no_scip_guard: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(st.snapshot("r").unwrap().unwrap(), base);
    }
}
