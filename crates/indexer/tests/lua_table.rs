use cg_core::Store;
use cg_indexer::index;
use std::fs;
use tempfile::tempdir;
#[test]
fn same_local_table_only_and_no_edges_after_mutation_or_shadow() {
    for ext in ["lua", "luau"] {
        let d = tempdir().unwrap();
        let base="local T = {}\nlocal Other = {}\nfunction T.go() end\nfunction Other.go() end\nfunction T:more() T.go() end\nfunction Other:more() end\nT.go()\nT:more()\nUnknown.go()\n";
        let p = d.path().join(format!("app.{ext}"));
        let mut st = Store::memory().unwrap();
        for (extra, want) in [
            ("", 3),
            ("T.go = replacement\n", 1),
            ("function f(T) T.go() end\n", 0),
            ("T[k] = replacement\n", 0),
            ("rawset(T, k, replacement)\n", 0),
            ("function T.go() end\n", 1),
            ("T = Other\n", 0),
            ("local alias = T\nalias.go = replacement\nT.go()\n", 0),
            ("for _, T in pairs(tables) do T.go() end\n", 0),
        ] {
            fs::write(&p, format!("{base}{extra}")).unwrap();
            index(&mut st, d.path(), "lua", &Default::default()).unwrap();
            let s = st.snapshot("lua").unwrap().unwrap();
            let f = &s.files[0];
            let out = f
                .edges
                .iter()
                .filter(|e| e.kind == "calls")
                .collect::<Vec<_>>();
            assert_eq!(out.len(), want, "{ext} {extra}: {out:?}");
            assert!(out.iter().all(|e| f
                .nodes
                .iter()
                .any(|n| n.id == e.target && n.qualified_name.starts_with("T::"))));
        }
    }
}

#[test]
fn constructed_local_prototypes_use_exact_module_and_receiver_sites() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("app.lua");
    let base="local Logger = {}\nLogger.__index = Logger\nfunction Logger.new() return setmetatable({}, Logger) end\nfunction Logger:Log() return 1 end\nlocal Other = {}\nOther.__index = Other\nfunction Other.new() return setmetatable({}, Other) end\nfunction Other:Log() return 2 end\nlocal function useLogger()\n local lg=Logger.new(); return lg:Log()\nend\nlocal function useOther()\n local v=Other.new(); return v:Log()\nend\nreturn useLogger, useOther\n";
    let mut store = Store::memory().unwrap();
    let hits = |st: &Store| {
        let snap = st.snapshot("lua").unwrap().unwrap();
        let f = snap.files.iter().find(|f| f.path == "app.lua").unwrap();
        let mut edges = f
            .edges
            .iter()
            .filter(|e| e.metadata["basis"] == "lua-local-prototype")
            .map(|e| {
                assert_eq!(e.dispatch_semantics(), Some("possible-virtual"));
                let from = f.nodes.iter().find(|n| n.id == e.source).unwrap();
                let to = f.nodes.iter().find(|n| n.id == e.target).unwrap();
                (
                    from.name.clone(),
                    to.qualified_name.clone(),
                    e.line,
                    e.column,
                )
            })
            .collect::<Vec<_>>();
        edges.sort();
        edges
    };
    let want = vec![
        ("useLogger".into(), "Logger::Log".into(), Some(10), Some(31)),
        ("useOther".into(), "Other::Log".into(), Some(13), Some(29)),
    ];
    for (label, bad) in [
        (
            "foreign metatable",
            base.replace("setmetatable({}, Logger)", "setmetatable({}, Other)"),
        ),
        (
            "factory arity",
            base.replace("function Logger.new()", "function Logger.new(x)"),
        ),
        (
            "factory receiver argument",
            base.replace("local lg=Logger.new()", "local lg=Logger.new(1)"),
        ),
        (
            "constructor shadow",
            format!("local setmetatable = {{}}\n{base}"),
        ),
        (
            "unknown index",
            base.replace("Logger.__index = Logger", "Logger.__index = Other"),
        ),
        (
            "receiver rebinding",
            base.replace("return lg:Log()", "lg=Other.new(); return lg:Log()"),
        ),
        (
            "unrelated alias",
            base.replace(
                "local function useLogger()",
                "local alias=Logger\nlocal function useLogger()",
            ),
        ),
        (
            "unknown member write",
            base.replace(
                "local function useOther()",
                "Logger.Log=Other.Log\nlocal function useOther()",
            ),
        ),
        (
            "extra setter",
            base.replace(
                "function Logger:Log() return 1 end",
                "function Logger:Log() return 1 end\nfunction Logger:Log() return 4 end",
            ),
        ),
        (
            "method side effects",
            base.replace(
                "return 1 end",
                "self.Log=function() return 8 end; return 1 end",
            ),
        ),
        (
            "table escape",
            base.replace("return useLogger, useOther", "return Logger"),
        ),
        (
            "caller arity",
            base.replace(
                "local function useLogger()",
                "local function useLogger(Logger)",
            ),
        ),
    ] {
        fs::write(&path, base).unwrap();
        index(&mut store, dir.path(), "lua", &Default::default()).unwrap();
        assert_eq!(hits(&store), want, "base before {label}");
        fs::write(&path, bad).unwrap();
        index(&mut store, dir.path(), "lua", &Default::default()).unwrap();
        assert!(hits(&store).is_empty(), "{label}: {:?}", hits(&store));
    }
    fs::write(&path, base).unwrap();
    index(&mut store, dir.path(), "lua", &Default::default()).unwrap();
    let mut fresh = Store::memory().unwrap();
    index(&mut fresh, dir.path(), "lua", &Default::default()).unwrap();
    assert_eq!(hits(&store), hits(&fresh));
    // A deliberately synthetic empty document tests authority, not a Lua
    // compiler. The coverage mark must suppress this heuristic.
    let artifact = dir.path().join("coverage.scip");
    fs::write(&artifact, b"\x12\x09\x0a\x07app.lua").unwrap();
    index(
        &mut store,
        dir.path(),
        "lua",
        &cg_indexer::IndexOptions {
            scip: vec![artifact],
            ..Default::default()
        },
    )
    .unwrap();
    assert!(hits(&store).is_empty());
}
