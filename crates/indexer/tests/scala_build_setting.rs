#![cfg(unix)]
use cg_core::Store;
use cg_indexer::{index, IndexOptions};
use std::{fs, path::Path};
use tempfile::tempdir;
const SRC:&str="class Point(x: Int) { def dist(): Int = x }\nclass Other { def dist(): Int = 0 }\nobject Main { def run(): Unit = { Point(3).dist() } }\n";
const CFG: &str = "scalaVersion := \"3.3.8\"\n";
fn find(
    db: &mut Store,
    root: &Path,
    o: &IndexOptions,
) -> (String, Vec<(String, String, Option<String>)>) {
    let report = index(db, root, "r", o).unwrap();
    let snapshot = db.snapshot("r").unwrap().unwrap();
    let mut e = vec![];
    for f in &snapshot.files {
        for x in &f.edges {
            if x.metadata["basis"] == "scala-local-declared-factory-result" {
                let target = &f
                    .nodes
                    .iter()
                    .find(|n| n.id == x.target)
                    .unwrap()
                    .qualified_name;
                let from = &f.nodes.iter().find(|n| n.id == x.source).unwrap().name;
                let version = x.metadata["scalaVersion"].as_str();
                assert_eq!(
                    x.metadata["sourceSetting"].as_str(),
                    version.map(|_| "build.sbt:scalaVersion")
                );
                assert_eq!(x.metadata["runtimeVerified"], false);
                e.push((from.clone(), target.clone(), version.map(str::to_owned)));
            }
        }
    }
    (report.revision, e)
}
#[test]
fn warm_version_only_and_conflicting_settings_change_proxy_not_case_class() {
    let t = tempdir().unwrap();
    let dir = t.path();
    let mut db = Store::memory().unwrap();
    let s = dir.join("Main.scala");
    let cfg = dir.join("build.sbt");
    fs::write(&s, SRC).unwrap();
    let opt = Default::default();
    let (no, e) = find(&mut db, dir, &opt);
    assert!(e.is_empty());
    fs::write(&cfg, CFG).unwrap();
    let (yes, e) = find(&mut db, dir, &opt);
    assert_ne!(no, yes);
    assert_eq!(
        e,
        [("run".into(), "Point::dist".into(), Some("3.3.8".into()))]
    );
    for input in [
        "scalaVersion := \"2.13.16\"\n",
        "scalaVersion := sys.env(\"SCALA\")\n",
        "scalaVersion := \"3.3.8\"\nscalaVersion := \"2.13.16\"",
        "scalaVersion := \"3.3.8-RC1\"",
        "scalaVersion := \"3.x\"",
    ] {
        fs::write(&cfg, input).unwrap();
        let (rev, e) = find(&mut db, dir, &opt);
        assert_ne!(yes, rev);
        assert!(e.is_empty(), "{input}");
    }
    fs::write(&cfg, CFG).unwrap();
    for name in ["project", "alternate.sbt", "pom.xml"] {
        let path = dir.join(name);
        fs::write(&path, "ambiguous").unwrap();
        assert!(find(&mut db, dir, &opt).1.is_empty(), "{name}");
        fs::remove_file(path).unwrap();
        assert_eq!(find(&mut db, dir, &opt).1.len(), 1);
    }
    fs::write(&s, format!("//> using scala 2.13.16\n{SRC}")).unwrap();
    assert!(find(&mut db, dir, &opt).1.is_empty());
    fs::write(&s, SRC).unwrap();
    fs::remove_file(&cfg).unwrap();
    let tmp = tempdir().unwrap();
    let external = tmp.path().join("version");
    fs::write(&external, CFG).unwrap();
    std::os::unix::fs::symlink(&external, &cfg).unwrap();
    assert!(find(&mut db, dir, &opt).1.is_empty());
    fs::remove_file(&cfg).unwrap();
    fs::write(&s, SRC.replace("class Point", "case class Point")).unwrap();
    assert_eq!(
        find(&mut db, dir, &opt).1,
        [("run".into(), "Point::dist".into(), None)]
    );
}
#[test]
fn metadata_never_overrides_companion_private_constructor_scip_or_nested_project() {
    let dir = tempdir().unwrap();
    let mut db = Store::memory().unwrap();
    let cfg = dir.path().join("build.sbt");
    let src = dir.path().join("Main.scala");
    fs::write(&cfg, CFG).unwrap();
    let opt = Default::default();
    for bad in [
        SRC.replace("class Point(x: Int)", "class Point private (x: Int)"),
        SRC.replace("class Point(x: Int)", "abstract class Point(x: Int)"),
        format!("{SRC}\nobject Point {{ def apply(x: Int): Other = new Other }}\n"),
        format!("{SRC}\nclass Int\n"),
        SRC.replace("def run():", "def run(Point: Unknown):"),
    ] {
        fs::write(&src, &bad).unwrap();
        assert!(find(&mut db, dir.path(), &opt).1.is_empty(), "{bad}");
    }
    let nested = dir.path().join("sub");
    fs::create_dir(&nested).unwrap();
    fs::remove_file(&src).unwrap();
    fs::write(nested.join("Main.scala"), SRC).unwrap();
    assert!(find(&mut db, dir.path(), &opt).1.is_empty());
    fs::remove_file(nested.join("Main.scala")).unwrap();
    fs::write(&src, SRC).unwrap();
    assert_eq!(find(&mut db, dir.path(), &opt).1.len(), 1);
    let input = tempdir().unwrap();
    let scip = input.path().join("index.scip");
    fs::write(&scip, b"\x12\x0c\x0a\x0aMain.scala").unwrap();
    assert!(find(
        &mut db,
        dir.path(),
        &IndexOptions {
            scip: vec![scip],
            ..Default::default()
        }
    )
    .1
    .is_empty());
}
