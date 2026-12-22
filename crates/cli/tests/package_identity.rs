//! User-visible CLI impact on source-backed Cargo integration tests, with negative ownership controls.
use cg_core::{Snapshot, Store};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::tempdir;
const CORE: &str = "crates/core";
const TEST: &str = "crates/core/tests/graph_store.rs";
const DEF: &str = "crates/core/src/store.rs";
// Use the actual project files, including its grouped use tree and public re-export. No packaged
// examples or Cargo subcommands: this is an index/affected consumer, not a test of Cargo itself.
const FILES: [(&str, &str); 4] = [
    ("Cargo.toml", include_str!("../../core/Cargo.toml")),
    ("src/lib.rs", include_str!("../../core/src/lib.rs")),
    ("src/store.rs", include_str!("../../core/src/store.rs")),
    (
        "tests/graph_store.rs",
        include_str!("../../core/tests/graph_store.rs"),
    ),
];
fn put(p: &Path, f: &str, s: &str) {
    let p = p.join(f);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap()
}
struct GraphCli {
    db: PathBuf,
    source: PathBuf,
}
impl GraphCli {
    fn run(&self, args: &[&str]) -> Value {
        let out = Command::new(env!("CARGO_BIN_EXE_codeweave"))
            .arg("--db")
            .arg(&self.db)
            .args(["--repo", "sample"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    }
    fn publish(&self, cmd: &str) -> Value {
        self.run(&[cmd, self.source.to_str().unwrap()])
    }
    fn affected(&self, path: &str) -> BTreeSet<String> {
        let v = self.run(&["affected", path, "--filter", "**/tests/*.rs"]);
        assert_eq!(v["truncated"], false);
        v["affectedTests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap().into())
            .collect()
    }
    fn graph(&self) -> Snapshot {
        Store::open_read_only(&self.db)
            .unwrap()
            .snapshot("sample")
            .unwrap()
            .unwrap()
    }
}
fn imported_stores(g: &Snapshot, from: &str) -> BTreeSet<(String, u32)> {
    let ids: BTreeMap<_, _> = g
        .files
        .iter()
        .flat_map(|f| {
            f.nodes
                .iter()
                .map(|n| (n.id.as_str(), (f.path.as_str(), n)))
        })
        .collect();
    g.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter_map(|e| {
            let (a, _) = ids[e.source.as_str()];
            let (b, n) = ids[e.target.as_str()];
            (a == from && b != a && n.name == "Store" && e.kind == "imports").then(|| {
                (
                    b.into(),
                    e.line.expect("checked use-site edge must cite its line"),
                )
            })
        })
        .collect()
}
fn singleton(path: &str, line: u32) -> BTreeSet<(String, u32)> {
    [(path.into(), line)].into_iter().collect()
}
#[test]
fn actual_core_store_grouped_import_reaches_its_own_integration_test_not_foreign_or_shadowed_names()
{
    let t = tempdir().unwrap();
    let cli = GraphCli {
        db: t.path().join("graph.sqlite"),
        source: t.path().join("repo"),
    };
    let ours = cli.source.join(CORE);
    for (f, s) in FILES {
        put(&ours, f, s);
    }
    // Sibling package exporting a structurally identical Store but with a different crate name.
    let decoy = cli.source.join("crates/foreign");
    put(
        &decoy,
        "Cargo.toml",
        "[package]\nname=\"foreign-store\"\nversion=\"0.1.0\"\nedition=\"2021\"\n",
    );
    put(&decoy, "src/lib.rs", "mod store;\npub use store::Store;\n");
    put(
        &decoy,
        "src/store.rs",
        "pub struct Store { pub n: u8 }\nimpl Store { pub fn memory()->Self { Self { n: 0 } } }\n",
    );
    put(
        &decoy,
        "tests/other.rs",
        "use foreign_store::Store;\n#[test] fn own(){let _=Store::memory();}\n",
    );
    // No explicit Cargo dependency on cg-core; similarly named source is not an import licence.
    put(
        &decoy,
        "tests/missing_dep.rs",
        "use cg_core::Store;\n#[test] fn unrelated(){let _=std::mem::size_of::<Store>();}\n",
    );
    put(&ours,"tests/shadow.rs","mod cg_core { pub struct Store { pub n: u8 } }\nuse cg_core::Store;\n#[test] fn shadow(){let _=Store { n: 0 };}\n");
    assert!(cli.publish("index")["published"].as_bool().unwrap());
    let before = cli.graph();
    let others = "crates/foreign/tests/other.rs";
    assert_eq!(imported_stores(&before, TEST), singleton(DEF, 1));
    assert_eq!(
        imported_stores(&before, others),
        singleton("crates/foreign/src/store.rs", 1)
    );
    for name in [
        "crates/foreign/tests/missing_dep.rs",
        "crates/core/tests/shadow.rs",
    ] {
        assert!(
            !imported_stores(&before, name).iter().any(|(p, _)| p == DEF),
            "{name}"
        );
    }
    let hits = cli.affected(DEF);
    assert!(hits.contains(TEST), "{hits:?}");
    assert!(!hits.contains(others));
    assert!(!hits.contains("crates/foreign/tests/missing_dep.rs"));
    assert!(!hits.contains("crates/core/tests/shadow.rs"));
    // Changing ONLY how the manifest exposes the library invalidates the previously valid import.
    put(
        &ours,
        "Cargo.toml",
        &format!("{}\n[lib]\nname=\"renamed_lib\"\n", FILES[0].1),
    );
    let warm = cli.publish("sync");
    assert_ne!(warm["revision"].as_str(), Some(before.revision.as_str()));
    assert!(warm["reused"].as_u64().unwrap() >= 6, "{warm}");
    assert!(imported_stores(&cli.graph(), TEST).is_empty());
    assert!(!cli.affected(DEF).contains(TEST));
    put(&ours, "Cargo.toml", FILES[0].1);
    // Removing the explicit re-export must not silently fall back to another private Store.
    put(
        &ours,
        "src/lib.rs",
        &FILES[1]
            .1
            .replace("pub use store::Store;", "// Removed public name."),
    );
    cli.publish("sync");
    assert!(imported_stores(&cli.graph(), TEST).is_empty());
    put(&ours, "src/lib.rs", FILES[1].1);
    cli.publish("sync");
    assert_eq!(imported_stores(&cli.graph(), TEST), singleton(DEF, 1));
    assert!(cli.affected(DEF).contains(TEST));
}
