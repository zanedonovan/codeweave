use cg_core::{GraphFile, Store};
use cg_indexer::{index, IndexOptions};
use std::{fs, path::Path};
use tempfile::tempdir;
const SCALA: &str = r#"package sample
trait Base { def shared(): Unit = {} }
class Widget extends Base
object Factory { def make(): Widget = new Widget() }
case class Point(x: Int) { def dist(): Int = x }
class Decoy { def dist(): Int = 0; def shared(): Unit = {} }
object Main { def run(): Unit = { /* 🧪 */ Factory.make().shared(); Point(3).dist() } }
"#;
const PHP_DEF: &str = r#"<?php
namespace App;
class ApiClient {
 public static function for(string $c): self { return new self; }
 public function createOrder(array $p): array { return []; }
}
"#;
const PHP_USE: &str = r#"<?php
namespace App;
class Dispatch { public function handle(): void { /* 🧪 */ ApiClient::for('x')->createOrder([]); } }
"#;
fn scan(store: &mut Store, dir: &Path, o: &IndexOptions) -> Vec<GraphFile> {
    index(store, dir, "r", o).unwrap();
    store.snapshot("r").unwrap().unwrap().files
}
fn hits<'a>(files: &'a [GraphFile], lang: &str) -> Vec<(&'a str, &'a str, &'a str, u32, u32)> {
    let mut a = vec![];
    for f in files {
        for e in &f.edges {
            if !e.metadata["basis"]
                .as_str()
                .is_some_and(|s| s.starts_with(lang))
            {
                continue;
            }
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert_eq!(
                (&e.kind, &e.provenance),
                (&"calls".to_string(), &"heuristic".to_string())
            );
            let n = files
                .iter()
                .flat_map(|f| &f.nodes)
                .find(|n| n.id == e.target)
                .unwrap();
            let caller = f.nodes.iter().find(|n| n.id == e.source).unwrap();
            a.push((
                caller.name.as_str(),
                n.qualified_name.as_str(),
                n.file_path.as_str(),
                e.line.unwrap(),
                e.column.unwrap(),
            ));
        }
    }
    a.sort();
    a
}
fn pos(s: &str, needle: &str) -> u32 {
    let row = s.lines().find(|l| l.contains(needle)).unwrap();
    row[..row.find(needle).unwrap()].encode_utf16().count() as u32
}
#[test]
fn scala_object_trait_and_real_case_class_are_not_versionless_creator_proxies() {
    let dir = tempdir().unwrap();
    let mut db = Store::memory().unwrap();
    let p = dir.path().join("Main.scala");
    fs::write(&p, SCALA).unwrap();
    let files = scan(&mut db, dir.path(), &Default::default());
    assert_eq!(
        hits(&files, "scala-local"),
        vec![
            (
                "run",
                "Base::shared",
                "Main.scala",
                7,
                pos(SCALA, "Factory.make")
            ),
            (
                "run",
                "Point::dist",
                "Main.scala",
                7,
                pos(SCALA, "Point(3)")
            )
        ]
    );
    let wrong = SCALA.replace("case class Point", "class Point");
    fs::write(&p, &wrong).unwrap();
    let files = scan(&mut db, dir.path(), &Default::default());
    assert_eq!(
        hits(&files, "scala-local")
            .iter()
            .map(|x| x.1)
            .collect::<Vec<_>>(),
        ["Base::shared"]
    );
    for broken in [
        SCALA
            .replace("case class Point", "class Point")
            .replace("object Factory {", "object Factory extends Unknown {"),
        SCALA.replace("def run():", "def run(Factory: Unknown, Point: Unknown):"),
        SCALA
            .replace(
                "def shared(): Unit = {} }\nclass Widget",
                "def shared(): Unit }\nclass Widget",
            )
            .replace("Point(3)", "Point(3L)"),
        SCALA
            .replace(
                "object Main {",
                "object Point { def apply(x: Int): Decoy = new Decoy() }; object Main {",
            )
            .replace("def make(): Widget", "def make(): Unknown"),
        SCALA
            .replace(
                "class Widget extends Base",
                "class Widget extends Base with Unknown",
            )
            .replace("case class Point", "abstract case class Point"),
        SCALA.replace("object Main {", "import lib._\nobject Main {"),
        SCALA
            .replace("def make(): Widget", "private def make(): Widget")
            .replace("def dist(): Int = x", "private def dist(): Int = x"),
    ] {
        fs::write(&p, &broken).unwrap();
        let files = scan(&mut db, dir.path(), &Default::default());
        assert!(hits(&files, "scala-local").is_empty(), "{broken}");
    }
}
#[test]
fn scala_builtin_int_can_be_shadowed_in_current_or_neighboring_file() {
    let dir = tempdir().unwrap();
    let mut db = Store::memory().unwrap();
    let p = dir.path().join("Main.scala");
    for (main, other, expect) in [
        (SCALA.to_string(), "package other\nclass Int", 2),
        (
            format!("{SCALA}\nclass Int"),
            "package other\nclass Other",
            1,
        ),
        (SCALA.into(), "package sample\ntype Int = String", 1),
        (SCALA.into(), "package other\ntype Int = String", 2),
    ] {
        fs::write(&p, main).unwrap();
        fs::write(dir.path().join("Sibling.scala"), other).unwrap();
        let files = scan(&mut db, dir.path(), &Default::default());
        let actual = hits(&files, "scala-local");
        assert_eq!(actual.len(), expect, "{other}");
        if expect == 1 {
            assert_eq!(actual[0].1, "Base::shared");
        }
    }
}
#[test]
fn php_requires_unique_public_static_self_and_scope_on_both_files() {
    let dir = tempdir().unwrap();
    let mut db = Store::memory().unwrap();
    let def = dir.path().join("Api.php");
    let consumer = dir.path().join("Dispatch.php");
    fs::write(&def, PHP_DEF).unwrap();
    fs::write(&consumer, PHP_USE).unwrap();
    let files = scan(&mut db, dir.path(), &Default::default());
    assert_eq!(
        hits(&files, "php-public"),
        [(
            "handle",
            "App::ApiClient::createOrder",
            "Api.php",
            3,
            pos(PHP_USE, "ApiClient::")
        )]
    );
    for (src, caller) in [
        (
            PHP_DEF.replace("static function for", "function for"),
            PHP_USE.into(),
        ),
        (PHP_DEF.replace(": self", ": static"), PHP_USE.into()),
        (PHP_DEF.replace(": self", ": ?self"), PHP_USE.into()),
        (
            PHP_DEF.replace(
                "public function createOrder",
                "protected function createOrder",
            ),
            PHP_USE.into(),
        ),
        (PHP_DEF.replace("string $c", "int $c"), PHP_USE.into()),
        (
            PHP_DEF.replace("class ApiClient", "class ApiClient extends Unknown"),
            PHP_USE.into(),
        ),
        (
            PHP_DEF.into(),
            PHP_USE.replace("namespace App;", "namespace Different;"),
        ),
        (
            PHP_DEF.into(),
            PHP_USE.replace("namespace App;", "namespace App; use Foreign\\ApiClient;"),
        ),
        (
            PHP_DEF.into(),
            PHP_USE.replace("->createOrder([])", "->createOrder(x: [])"),
        ),
        (
            PHP_DEF.into(),
            PHP_USE.replace("::for('x')", "::for('x', 'y')"),
        ),
    ] {
        fs::write(&def, &src).unwrap();
        fs::write(&consumer, &caller).unwrap();
        let files = scan(&mut db, dir.path(), &Default::default());
        assert!(hits(&files, "php-public").is_empty(), "{src}\n{caller}");
    }
    fs::write(&def, PHP_DEF).unwrap();
    fs::write(&consumer, PHP_USE).unwrap();
    let decoy = dir.path().join("Also.php");
    for (namespace, n) in [("Other", 1), ("App", 0), ("Other", 1)] {
        fs::write(
            &decoy,
            format!("<?php\nnamespace {namespace}; class aPiCLIent {{}}"),
        )
        .unwrap();
        let files = scan(&mut db, dir.path(), &Default::default());
        assert_eq!(hits(&files, "php-public").len(), n);
    }
    for (ns, expected) in [("App", 0), ("Other", 1)] {
        fs::write(
            &decoy,
            format!("<?php namespace {ns} {{ if (flag()) {{class ApiClient {{}}}} }}"),
        )
        .unwrap();
        let files = scan(&mut db, dir.path(), &Default::default());
        assert_eq!(hits(&files, "php-public").len(), expected, "braced {ns}");
    }
    let sub = dir.path().join("unrelated");
    fs::create_dir(&sub).unwrap();
    fs::rename(&def, sub.join("Api.php")).unwrap();
    let files = scan(&mut db, dir.path(), &Default::default());
    assert!(hits(&files, "php-public").is_empty());
}
#[test]
fn authoritative_documents_win_even_on_php_factory_target_and_warm_recompute() {
    let t = tempdir().unwrap();
    let input = tempdir().unwrap();
    let mut db = Store::memory().unwrap();
    for (p, s) in [
        ("Main.scala", SCALA),
        ("Api.php", PHP_DEF),
        ("Dispatch.php", PHP_USE),
    ] {
        fs::write(t.path().join(p), s).unwrap();
    }
    let overlay = input.path().join("index.scip");
    for (path, ns, np) in [
        ("Api.php", 2, 0),
        ("Dispatch.php", 2, 0),
        ("Main.scala", 0, 1),
    ] {
        let mut bytes = vec![0x12, 2 + path.len() as u8, 0x0a, path.len() as u8];
        bytes.extend(path.as_bytes());
        fs::write(&overlay, bytes).unwrap();
        let files = scan(
            &mut db,
            t.path(),
            &IndexOptions {
                scip: vec![overlay.clone()],
                no_scip_guard: true, // each step deliberately replaces the authoritative document set
                ..Default::default()
            },
        );
        assert_eq!(
            (
                hits(&files, "scala-local").len(),
                hits(&files, "php-public").len()
            ),
            (ns, np)
        );
    }
    let files = scan(
        &mut db,
        t.path(),
        &IndexOptions {
            no_scip_guard: true,
            ..Default::default()
        },
    );
    assert_eq!(
        (
            hits(&files, "scala-local").len(),
            hits(&files, "php-public").len()
        ),
        (2, 1)
    );
}

#[test]
fn explicit_local_bindings_retract_on_scope_changes_and_agree_with_fresh() {
    let dir = tempdir().unwrap();
    let mut db = Store::memory().unwrap();
    let php = "<?php\nclass Logger { function log(){return 1;} }\nclass Other { function log(){return 2;} }\nfunction make(){ $x = new Logger(); return $x->log(); }\nfunction callOther(Other $x){return $x->log();}\n";
    let scala = "class Logger { def log(): Int = 1 }\nobject A { def use(): Int = { val lg = new Logger(); lg.log() } }\n";
    let pp = dir.path().join("Svc.php");
    let sp = dir.path().join("Svc.scala");
    let dp = dir.path().join("Other.php");
    let ds = dir.path().join("Other.scala");
    fs::write(&dp, "<?php namespace unrelated; class Logger {}\n").unwrap();
    fs::write(&ds, "package elsewhere\nclass Logger {}\n").unwrap();
    let local = |db: &mut Store| {
        let files = scan(db, dir.path(), &Default::default());
        let mut facts = vec![];
        for f in &files {
            for e in &f.edges {
                if !matches!(
                    e.metadata["basis"].as_str(),
                    Some("php-local-declared-member" | "scala-local-declared-member")
                ) {
                    continue;
                }
                assert_eq!(e.metadata["runtimeVerified"], false);
                assert_eq!(e.metadata["dispatch"], "possible-virtual");
                let a = f.nodes.iter().find(|n| n.id == e.source).unwrap();
                let b = f.nodes.iter().find(|n| n.id == e.target).unwrap();
                facts.push((a.name.clone(), b.qualified_name.clone()));
            }
        }
        facts.sort();
        facts
    };
    fs::write(&pp, php).unwrap();
    fs::write(&sp, scala).unwrap();
    let want = vec![
        ("callOther".into(), "Other::log".into()),
        ("make".into(), "Logger::log".into()),
        ("use".into(), "Logger::log".into()),
    ];
    assert_eq!(local(&mut db), want);
    for (p, s, excluded) in [
        (
            php.replace("function log()", "private function log()"),
            scala.into(),
            vec!["callOther", "make"],
        ),
        (
            php.replace(
                "return $x->log(); }",
                "$x = new Other(); return $x->log(); }",
            ),
            scala.into(),
            vec!["make"],
        ),
        (
            php.replace("Other $x", "?Other $x"),
            scala.into(),
            vec!["callOther"],
        ),
        (
            php.replace(
                "class Logger {",
                "class Logger { function __construct($required){} ",
            ),
            scala.into(),
            vec!["make"],
        ),
        (
            php.replace("<?php", "<?php use Elsewhere\\Helper as Alias;"),
            scala.into(),
            vec!["make", "callOther"],
        ),
        (
            php.replace("Other $x", "Other $X"),
            scala.into(),
            vec!["callOther"],
        ),
        (
            php.replace(
                "class Other { function log(){return 2;} }",
                "abstract class Other { abstract public function log(); }",
            ),
            scala.into(),
            vec!["callOther"],
        ),
        (
            php.into(),
            format!("import unrelated.Logger\n{scala}"),
            vec!["use"],
        ),
        (
            php.into(),
            scala.replace("object A {", "object A { type Logger = AnyRef;"),
            vec!["use"],
        ),
        (php.into(), scala.replace("val lg", "var lg"), vec!["use"]),
        (
            php.into(),
            scala.replace("def log()", "private def log()"),
            vec!["use"],
        ),
        (
            php.into(),
            scala.replace("class Logger {", "class Logger(i: Int) {"),
            vec!["use"],
        ),
        (
            php.into(),
            scala.replace("def log():", "def log(n: Int): Int = n; def log():"),
            vec!["use"],
        ),
    ] {
        fs::write(&pp, p).unwrap();
        fs::write(&sp, s).unwrap();
        let got = local(&mut db);
        assert_eq!(
            got,
            want.iter()
                .filter(|(k, _)| !excluded.contains(&k.as_str()))
                .cloned()
                .collect::<Vec<_>>(),
            "{excluded:?}"
        );
        assert_eq!(got, local(&mut Store::memory().unwrap()));
    }
    fs::write(&pp, php).unwrap();
    fs::write(&sp, scala).unwrap();
    fs::write(&dp, "<?php class LOGGER {}\n").unwrap();
    fs::write(&ds, "class Logger {}\n").unwrap();
    assert_eq!(
        local(&mut db),
        vec![("callOther".into(), "Other::log".into())]
    );
    fs::remove_file(dp).unwrap();
    fs::remove_file(ds).unwrap();
    assert_eq!(local(&mut db), want);
    let ext = tempdir().unwrap();
    let artifact = ext.path().join("proof.scip");
    for (file, remaining) in [("Svc.php", 1), ("Svc.scala", 2)] {
        let mut b = vec![0x12, 2 + file.len() as u8, 0x0a, file.len() as u8];
        b.extend(file.as_bytes());
        fs::write(&artifact, b).unwrap();
        let f = scan(
            &mut db,
            dir.path(),
            &IndexOptions {
                scip: vec![artifact.clone()],
                no_scip_guard: true,
                ..Default::default()
            },
        );
        assert_eq!(
            hits(&f, "php-local-declared-member").len()
                + hits(&f, "scala-local-declared-member").len(),
            remaining
        );
    }
}

mod php_members {
    use super::*;
    fn put(dir: &Path, rel: &str, s: &str) {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap()
    }
    fn facts(
        db: &mut Store,
        dir: &Path,
        opt: &IndexOptions,
    ) -> Vec<(String, String, String, u32, u32, String)> {
        let f = scan(db, dir, opt);
        let mut out = vec![];
        for file in &f {
            for e in &file.edges {
                let Some(b) = e.metadata["basis"].as_str().filter(|s| {
                    [
                        "php-declared-receiver-member",
                        "php-private-property-assigned-from-typed-input",
                        "php-dir-literal",
                        "php-declared-type-binding",
                    ]
                    .contains(s)
                }) else {
                    continue;
                };
                let t = f
                    .iter()
                    .flat_map(|f| &f.nodes)
                    .find(|n| n.id == e.target)
                    .unwrap();
                let owner = file.nodes.iter().find(|n| n.id == e.source).unwrap();
                assert_eq!(e.metadata["runtimeVerified"], false);
                if e.kind == "calls" {
                    assert_eq!(e.dispatch_semantics(), Some("possible-virtual"))
                }
                out.push((
                    owner.qualified_name.clone(),
                    t.file_path.clone(),
                    t.qualified_name.clone(),
                    e.line.unwrap(),
                    e.column.unwrap(),
                    b.into(),
                ));
            }
        }
        out.sort();
        out
    }
    const USER:&str="<?php\nnamespace App;\nuse Lib\\Contract as Bound;\nclass User {\n public function __construct(private readonly Bound $x) {}\n public function run(){/* 🗻 */return $this->x->go();}\n}\n";
    const TARGET: &str = "<?php\nnamespace Lib;\ninterface Contract { public function go(); }";
    #[test]
    fn imported_interface_uses_actual_alias_case_and_retracts_on_deletion_or_ambiguity() {
        let dir = tempdir().unwrap();
        let p = dir.path();
        let mut db = Store::memory().unwrap();
        let a = "src/App/User.php";
        let b = "src/API/Contract.php";
        let c = "src/Other/Contract.php";
        put(p, a, USER);
        put(p, b, TARGET);
        put(p, c, &TARGET.replace("namespace Lib;", "namespace Other;"));
        let observe = |db: &mut Store| {
            let v = facts(db, p, &Default::default());
            assert_eq!(
                v,
                facts(&mut Store::memory().unwrap(), p, &Default::default())
            );
            v
        };
        let base = observe(&mut db);
        let calls = |v: &[(String, String, String, u32, u32, String)]| {
            v.iter()
                .filter(|x| x.5 == "php-declared-receiver-member")
                .cloned()
                .collect::<Vec<_>>()
        };
        let desired = calls(&base);
        assert_eq!(desired.len(), 1);
        assert_eq!(desired[0].0, "App::User::run");
        assert_eq!(
            (&desired[0].1, &desired[0].2, &desired[0].3, &desired[0].4),
            (
                &b.into(),
                &"Lib::Contract::go".into(),
                &6,
                &pos(USER, "$this->x")
            )
        );
        assert!(base
            .iter()
            .any(|e| e.5 == "php-declared-type-binding" && e.1 == b && e.3 == 3));
        for change in [
            USER.replace("Bound $x", "?Bound $x"),
            USER.replace("Bound $x", "self $x"),
            USER.replace("->x->", "->X->"),
            USER.replace("function run()", "static function run()"),
            USER.replace("class User {", "class User { use UnknownTrait;"),
            USER.replace("as Bound;", "as Bound;\nuse Other\\Contract as BOUND;"),
            USER.replace("->go()", "->go(1)"),
            USER.replace("return $this->x->go()", "return $this->x->next->go()"),
        ] {
            put(p, a, &change);
            assert!(calls(&observe(&mut db)).is_empty(), "{change}")
        }
        put(p, a, USER);
        for s in [
            TARGET.replace("public function", "private function"),
            TARGET.replace("function go()", "function go($v)"),
        ] {
            put(p, b, &s);
            assert!(calls(&observe(&mut db)).is_empty())
        }
        put(p, b, TARGET);
        put(p, c, TARGET);
        assert!(calls(&observe(&mut db)).is_empty());
        fs::remove_file(p.join(c)).unwrap();
        assert_eq!(calls(&observe(&mut db)), desired);
        fs::remove_file(p.join(b)).unwrap();
        assert!(calls(&observe(&mut db)).is_empty());
        put(p, b, TARGET);
        assert_eq!(calls(&observe(&mut db)), desired);
        let art = tempdir().unwrap();
        for rel in [a, b] {
            let mut bytes = vec![0x12, 2 + rel.len() as u8, 0x0a, rel.len() as u8];
            bytes.extend(rel.as_bytes());
            let ix = art.path().join("i.scip");
            fs::write(&ix, bytes).unwrap();
            assert!(calls(&facts(
                &mut db,
                p,
                &IndexOptions {
                    scip: vec![ix],
                    no_scip_guard: true,
                    ..Default::default()
                }
            ))
            .is_empty())
        }
    }
    #[test]
    fn magic_dir_is_distinct_from_cwd_search_and_from_dynamic_includes() {
        let root = tempdir().unwrap();
        let p = root.path();
        let mut db = Store::memory().unwrap();
        let target = "src/inc/file.php";
        put(p, target, "<?php function active(){}");
        put(p, "other/inc/file.php", "<?php function inert(){}");
        let probe = |s: &str, db: &mut Store| {
            put(p, "src/use.php", s);
            let a = facts(db, p, &Default::default());
            assert_eq!(
                a,
                facts(&mut Store::memory().unwrap(), p, &Default::default())
            );
            a.into_iter()
                .filter(|r| r.5 == "php-dir-literal")
                .collect::<Vec<_>>()
        };
        let root_include = "<?php\nrequire_once(__DIR__ . '/inc/file.php');\n";
        let yes = probe(root_include, &mut db);
        assert_eq!(yes.len(), 1);
        assert_eq!(yes[0].1, target);
        assert_eq!((yes[0].3, yes[0].4), (2, 0));
        for s in [
            "require 'inc/file.php';",
            "require './inc/file.php';",
            "require __DIR__ . '/../other/inc/file.php';",
            "require __DIR__ . '/inc/' . 'file.php';",
            "if (false) require __DIR__ . '/inc/file.php';",
            "require $here . '/inc/file.php';",
        ] {
            assert!(probe(&format!("<?php\n{s}"), &mut db).is_empty(), "{s}")
        }
        fs::remove_file(p.join(target)).unwrap();
        assert!(probe(root_include, &mut db).is_empty());
    }
    #[test]
    fn private_property_requires_one_observed_typed_assignment_and_new_requires_a_constructible_class(
    ) {
        let temp = tempdir().unwrap();
        let p = temp.path();
        let mut db = Store::memory().unwrap();
        let source="<?php
class Impl {public function go() {return 1;}}
class Client {private $service; public function set(Impl $x){$this->service=$x;} public function run(){return $this->service->go();}}
";
        let probe = |s: &str, db: &mut Store, basis: &str| {
            put(p, "Use.php", s);
            let f = facts(db, p, &Default::default());
            assert_eq!(
                f,
                facts(&mut Store::memory().unwrap(), p, &Default::default())
            );
            f.iter().filter(|e| e.5 == basis).count()
        };
        let observed = "php-private-property-assigned-from-typed-input";
        assert_eq!(probe(source, &mut db, observed), 1);
        for bad in [
            source.replace("set(Impl $x)", "set($x)"),
            source.replace("private $service", "public $service"),
            source.replace("=$x;", "=$x; $this->service=null;"),
            source.replace(
                "public function run",
                "public function reset(){$this->service=null;} public function run",
            ),
            source.replace("service=$x;", "Service=$x;"),
        ] {
            assert_eq!(probe(&bad, &mut db, observed), 0, "{bad}")
        }
        assert_eq!(probe(source, &mut db, observed), 1);
        let source = "<?php
class Impl {public function go(){return 1;}}
class Client {public function run(){ $obj=new Impl();return $obj->go();}}";
        let basis = "php-declared-receiver-member";
        assert_eq!(probe(source, &mut db, basis), 1);
        for def in [
            "interface Impl {public function go();}",
            "class Impl {public function __construct($x){} public function go(){}}",
            "class Impl {private function __construct(){} public function go(){}}",
            "abstract class Impl {public function go(){}}",
        ] {
            assert_eq!(
                probe(
                    &source.replace("class Impl {public function go(){return 1;}}", def),
                    &mut db,
                    basis
                ),
                0,
                "{def}"
            );
        }
    }
}
