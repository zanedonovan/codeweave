//! SQL-backed index/sync of a pinned source-local Gin-shaped library and an external Gin application.
use cg_core::Store;
use cg_indexer::index;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use tempfile::tempdir;
const CORE: &str = include_str!("gin_fixture/gin.go");
const APP: &str = include_str!("gin_fixture/app.go");
const MOD: &str = include_str!("gin_fixture/go.mod");
fn put(p: &Path, f: &str, s: &str) {
    let path = p.join(f);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, s).unwrap();
}
#[derive(Default, Debug)]
struct Facts {
    dispatch: BTreeSet<(String, String, String)>,
    route: BTreeSet<(String, String, String)>,
    routes: BTreeMap<String, bool>,
    registrations: BTreeSet<(String, String)>,
}
fn facts(s: &mut Store, p: &Path) -> Facts {
    index(s, p, "test", &Default::default()).unwrap();
    let files = s.snapshot("test").unwrap().unwrap().files;
    let ns: BTreeMap<_, _> = files
        .iter()
        .flat_map(|f| {
            f.nodes
                .iter()
                .map(|n| (n.id.as_str(), (f.path.as_str(), n)))
        })
        .collect();
    let mut out = Facts::default();
    for (_, n) in ns.values() {
        if n.kind == "route" && n.metadata["framework"] == "gin" {
            assert_eq!(n.metadata["registrationVerified"], false);
            out.routes.insert(
                n.name.clone(),
                n.metadata["pathPrefixKnown"].as_bool().unwrap(),
            );
        }
    }
    for e in files.iter().flat_map(|f| &f.edges) {
        if e.metadata["synthesizedBy"] == "gin-middleware-chain" {
            let (from, driver) = ns[e.source.as_str()];
            let (to, handler) = ns[e.target.as_str()];
            assert_eq!(driver.name, "Next");
            assert_eq!(driver.kind, "method");
            assert_eq!(handler.kind, "function");
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.metadata["registrationVerified"], false);
            assert!(e.metadata["registeredAt"].as_str().unwrap().contains(':'));
            out.dispatch
                .insert((from.into(), to.into(), handler.name.clone()));
        } else if e.metadata["framework"] == "gin" && e.metadata["basis"] == "framework-handler" {
            let (_, r) = ns[e.source.as_str()];
            let (path, h) = ns[e.target.as_str()];
            assert_eq!(e.kind, "references");
            out.route
                .insert((r.name.clone(), path.into(), h.name.clone()));
        } else if e.metadata["basis"] == "gin-typed-registration" {
            out.registrations.insert((
                ns[e.source.as_str()].1.name.clone(),
                ns[e.target.as_str()].1.name.clone(),
            ));
        }
    }
    out
}
fn triples(values: &[(&str, &str, &str)]) -> BTreeSet<(String, String, String)> {
    values
        .iter()
        .map(|&(a, b, c)| (a.into(), b.into(), c.into()))
        .collect()
}
fn local(p: &Path) {
    put(p, "go.mod", MOD);
    put(p, "gin.go", CORE);
    put(p, "app.go", APP);
}
#[test]
fn pinned_structural_registration_and_route_are_retracted_on_warm_source_change() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    local(p);
    let mut s = Store::memory().unwrap();
    let f = facts(&mut s, p);
    assert_eq!(
        f.dispatch,
        triples(&[
            ("gin.go", "app.go", "Logger"),
            ("gin.go", "app.go", "Recovery"),
            ("gin.go", "app.go", "getUser")
        ])
    );
    assert_eq!(f.route, triples(&[("GET /users", "app.go", "getUser")]));
    assert_eq!(
        f.routes,
        BTreeMap::from([("GET /users".into(), true), ("GET /inline".into(), true)])
    );
    assert_eq!(
        f.registrations,
        BTreeSet::from([
            ("setup".into(), "GET".into()),
            ("setup".into(), "Use".into())
        ])
    );
    // No receiver-indexed invocation, therefore not a known chain; don't copy forward old derived edges.
    put(
        p,
        "gin.go",
        &CORE.replace("c.handlers[c.index](c)", "_ = c.handlers[c.index]"),
    );
    let f = facts(&mut s, p);
    assert!(f.dispatch.is_empty());
    assert!(f.route.is_empty());
    assert!(f.routes.is_empty());
    put(p, "gin.go", CORE);
    put(p, "dupe.go", "package gin\nfunc Logger(c *int){}\n");
    let f = facts(&mut s, p);
    assert_eq!(
        f.dispatch,
        triples(&[
            ("gin.go", "app.go", "Recovery"),
            ("gin.go", "app.go", "getUser")
        ])
    );
    // A package can contain identically spelled methods under different build tags. Never select one silently.
    put(p, "dupe.go", "package gin\nfunc(e *Engine) GET(n int){}\n");
    let f = facts(&mut s, p);
    assert!(f.route.is_empty());
    assert_eq!(
        f.dispatch,
        triples(&[
            ("gin.go", "app.go", "Recovery"),
            ("gin.go", "app.go", "Logger")
        ])
    );
}
const EXTERNAL: &str = r#"package main
import g "github.com/gin-gonic/gin"
import web "shop/handlers"
func setup() {
    r := g.New()
    v := r.Group("/v1",web.Middleware)
    users := v.Group("/users")
    users.GET("/:id", web.Middleware, web.Show)
    r.Handle("POST", "/save", web.Save)
    r.GET("/inline",func(ctx *g.Context){})
    r.GET("/wrong",web.Wrong)
}
func mount(r *g.RouterGroup){ r.GET("/relative",web.Show) }
func shadow(r *g.Engine) { web := whatever(); r.GET("/shadow",web.Show) }
func reassigned(r *g.Engine){ r=elsewhere(); r.GET("/skip",web.Show) }
"#;
#[test]
fn external_canonical_routes_group_prefix_terminal_handler_scope_and_unknown_mount() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    put(p, "go.mod", "module shop\ngo 1.21\n");
    put(p, "main.go", EXTERNAL);
    let funcs = r#"package handlers
import gin "github.com/gin-gonic/gin"
func Show(c *gin.Context) {}
func Save(c *gin.Context) {}
func Middleware(c *gin.Context) {}
func Wrong(c *int) {}
"#;
    put(p, "handlers/h.go", funcs);
    put(
        p,
        "other/x.go",
        &funcs.replace("package handlers", "package other"),
    );
    let mut s = Store::memory().unwrap();
    let f = facts(&mut s, p);
    assert_eq!(
        f.route,
        triples(&[
            ("GET /v1/users/:id", "handlers/h.go", "Show"),
            ("POST /save", "handlers/h.go", "Save"),
            ("GET /relative", "handlers/h.go", "Show")
        ])
    );
    assert_eq!(f.routes["GET /relative"], false);
    assert_eq!(f.routes["GET /v1/users/:id"], true);
    assert_eq!(f.routes["GET /inline"], true);
    assert!(f.routes.contains_key("GET /shadow"));
    assert!(!f.routes.contains_key("GET /skip"));
    assert!(
        f.dispatch.is_empty(),
        "external gin source absent, no invented dispatcher"
    );
    put(
        p,
        "main.go",
        &EXTERNAL.replace("github.com/gin-gonic/gin", "example.invalid/fake/gin"),
    );
    let f = facts(&mut s, p);
    assert!(f.route.is_empty());
    assert!(f.routes.is_empty());
    put(p, "main.go", EXTERNAL);
    put(
        p,
        "handlers/h.go",
        &funcs.replace("github.com/gin-gonic/gin", "example.invalid/fake/gin"),
    );
    let f = facts(&mut s, p);
    assert!(f.route.is_empty());
    assert!(f.routes.contains_key("GET /v1/users/:id"));
}
#[test]
fn local_same_shape_without_typed_chain_shadowed_engine_and_handler_do_not_dispatch() {
    let t = tempdir().unwrap();
    let p = t.path();
    local(p);
    let mut s = Store::memory().unwrap();
    put(
        p,
        "gin.go",
        &CORE.replace("[]HandlerFunc", "[]func(*Context)"),
    );
    let f = facts(&mut s, p);
    assert!(f.route.is_empty() && f.dispatch.is_empty());
    put(p, "gin.go", CORE);
    put(
        p,
        "app.go",
        r#"package gin
func Show(c *Context){}
func shadowEngine() { type Engine struct{}; r:=&Engine{}; r.GET("/bad",Show) }
func f(r *Engine) { Show:=func(c *Context){}; r.GET("/good",Show) }
func h(s *Engine) { s.GET("/valid", Show) }
"#,
    );
    let f = facts(&mut s, p);
    assert!(!f.routes.contains_key("GET /bad"));
    assert_eq!(f.route, triples(&[("GET /valid", "app.go", "Show")]));
    assert!(f.routes.contains_key("GET /good"));
    assert_eq!(f.dispatch.len(), 1);
}

#[test]
fn known_library_in_same_go_module_links_group_middleware_but_adjacent_module_does_not() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut s = Store::memory().unwrap();
    put(p, "go.mod", "module github.com/gin-gonic/gin\ngo 1.21\n");
    put(
        p,
        "gin.go",
        &format!(
            "{CORE}\nfunc New() *Engine {{ return &Engine{{}} }}\ntype RouterGroup struct{{}}\nfunc(e *Engine) Group(s string,h ...HandlerFunc) *RouterGroup {{ return &RouterGroup{{}} }}\nfunc(r *RouterGroup) GET(s string,h ...HandlerFunc) {{}}\n"
        ),
    );
    let app = r#"package main
import g "github.com/gin-gonic/gin"
func Auth(c *g.Context){}
func Show(c *g.Context){}
func setup(){r:=g.New(); grp:=r.Group("/v1",Auth); grp.GET("/users",Show)}
"#;
    put(p, "examples/main.go", app);
    put(
        p,
        "gin_external_test.go",
        "package gin_test\nfunc Show(){}\n",
    );
    let f = facts(&mut s, p);
    assert_eq!(
        f.dispatch,
        triples(&[
            ("gin.go", "examples/main.go", "Auth"),
            ("gin.go", "examples/main.go", "Show")
        ])
    );
    assert_eq!(
        f.route,
        triples(&[("GET /v1/users", "examples/main.go", "Show")])
    );
    // Within the same repository but not the same module: no module graph/version/replace evidence.
    put(p, "examples/go.mod", "module separate\ngo 1.21\n");
    let f = facts(&mut s, p);
    assert!(f.dispatch.is_empty());
    assert_eq!(
        f.route,
        triples(&[("GET /v1/users", "examples/main.go", "Show")])
    );
}

#[test]
fn two_grouped_string_names_do_not_make_a_gin_verb() {
    let dir = tempdir().unwrap();
    local(dir.path());
    let mut st = Store::memory().unwrap();
    assert!(facts(&mut st, dir.path()).routes.contains_key("GET /users"));
    put(
        dir.path(),
        "gin.go",
        &CORE.replace("GET(path string,", "GET(path, alias string,"),
    );
    put(
        dir.path(),
        "app.go",
        &APP.replace("GET(\"/users\",", "GET(\"/users\", \"alias\",")
            .replace("GET(\"/inline\",", "GET(\"/inline\", \"alias\","),
    );
    let f = facts(&mut st, dir.path());
    assert!(f.routes.is_empty());
    assert!(!f.dispatch.iter().any(|(_, _, h)| h == "getUser"));
}
#[path = "drupal_cases/mod.rs"]
mod drupal_cases;
#[path = "rest_evidence/mod.rs"]
mod rest_evidence;

#[test]
fn initialized_external_engine_and_local_composite_are_distinct() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    put(p, "go.mod", "module example.com/ginapp");
    let source = r#"package main
import g "github.com/gin-gonic/gin"
func Show(c *g.Context){}
func setup() {
    r:=g.Default()
    r.GET("/valid", Show)
    z:=&g.Engine{}
    z.GET("/uninitialized",Show)
    group:=r.Group("/v2")
    group.Handle("HEAD","/ready",Show)
}
"#;
    put(p, "main.go", source);
    let mut store = Store::memory().unwrap();
    let f = facts(&mut store, p);
    assert_eq!(
        f.route,
        triples(&[
            ("GET /valid", "main.go", "Show"),
            ("HEAD /v2/ready", "main.go", "Show")
        ])
    );
    assert!(!f.routes.contains_key("GET /uninitialized"));
    put(p, "main.go", &source.replace("&g.Engine{}", "g.New()"));
    assert!(
        facts(&mut store, p)
            .routes
            .contains_key("GET /uninitialized")
    );
    put(p, "main.go", source);
    assert!(
        !facts(&mut store, p)
            .routes
            .contains_key("GET /uninitialized")
    );
}

#[test]
fn nested_gin_receiver_rebinding_retracts_until_explicit_reinitialization() {
    // The local module supplies the Gin-shaped source and handler signatures.
    // These are static registration observations, not runtime dispatch proof.
    const LIBRARY_EXTRA: &str = "\nfunc New() *Engine { return &Engine{} }\ntype RouterGroup struct{}\nfunc(e *Engine) Group(s string,h ...HandlerFunc) *RouterGroup { return &RouterGroup{} }\nfunc(r *RouterGroup) GET(s string,h ...HandlerFunc) {}\n";
    const SOURCE: &str = r#"package main
import g "github.com/gin-gonic/gin"
func Before(c *g.Context){}
func After(c *g.Context){}
func Restored(c *g.Context){}
func GroupBefore(c *g.Context){}
func GroupAfter(c *g.Context){}
func GroupRestored(c *g.Context){}
func setup(toggle bool) {
    r := g.New()
    r.GET("/before", Before)
    if toggle {}
    r.GET("/after", After)
    r = g.New()
    r.GET("/restored", Restored)
    grp := r.Group("/v1")
    grp.GET("/known", GroupBefore)
    if toggle { }
    grp.GET("/after-group", GroupAfter)
    grp = r.Group("/stable")
    grp.GET("/fixed", GroupRestored)
}
func main(){}
"#;
    let t = tempdir().unwrap();
    let p = t.path();
    put(p, "go.mod", "module github.com/gin-gonic/gin\ngo 1.21\n");
    let library = format!("{CORE}{LIBRARY_EXTRA}");
    put(p, "gin.go", &library);
    put(p, "examples/main.go", SOURCE);
    // Similar handler spellings in another package are never the owner.
    put(
        p,
        "decoy/handlers.go",
        &SOURCE[..SOURCE.find("func setup").unwrap()].replace("package main", "package decoy"),
    );

    let sites = [
        ("r.GET", "/before", "/before", "Before", true),
        ("r.GET", "/after", "/after", "After", false),
        ("r.GET", "/restored", "/restored", "Restored", true),
        ("grp.GET", "/known", "/v1/known", "GroupBefore", true),
        (
            "grp.GET",
            "/after-group",
            "/v1/after-group",
            "GroupAfter",
            false,
        ),
        ("grp.GET", "/fixed", "/stable/fixed", "GroupRestored", true),
    ];
    let check = |db: &mut Store, changed: bool| {
        let f = facts(db, p);
        let s = db.snapshot("test").unwrap().unwrap();
        let wanted = sites.iter().filter(|x| !changed || x.4);
        assert_eq!(
            f.route,
            wanted
                .clone()
                .map(|x| (
                    format!("GET {}", x.2),
                    "examples/main.go".into(),
                    x.3.into()
                ))
                .collect::<BTreeSet<(String, String, String)>>()
        );
        assert_eq!(
            f.dispatch,
            wanted
                .clone()
                .map(|x| ("gin.go".into(), "examples/main.go".into(), x.3.into()))
                .collect::<BTreeSet<(String, String, String)>>()
        );
        assert_eq!(
            f.routes,
            wanted
                .map(|x| (format!("GET {}", x.2), true))
                .collect::<BTreeMap<String, bool>>()
        );
        let app = s
            .files
            .iter()
            .find(|f| f.path == "examples/main.go")
            .unwrap();
        let nodes = s.files.iter().flat_map(|f| &f.nodes).collect::<Vec<_>>();
        let owner = app.nodes.iter().find(|n| n.name == "setup").unwrap();
        for (raw, declared, _, handler, survives) in sites {
            let needle = format!("{raw}(\"{declared}\"");
            let line = SOURCE.lines().position(|l| l.contains(&needle)).unwrap() as u32 + 1;
            let col = 4;
            let qualified = !changed || survives;

            // The unambiguous extracted site remains even when the derived
            // receiver proof is withdrawn by a nested rebinding.
            let refs = app
                .references
                .iter()
                .filter(|r| {
                    r.reference_kind == "calls"
                        && r.line == line
                        && r.column == col
                        && r.reference_name == raw
                        && r.from_node_id == owner.id
                })
                .count();
            assert_eq!(refs, 1, "{raw}:{line}");
            let registrations = app
                .edges
                .iter()
                .filter(|e| {
                    e.metadata["basis"] == "gin-typed-registration"
                        && e.line == Some(line)
                        && e.column == Some(col)
                })
                .collect::<Vec<_>>();
            assert_eq!(registrations.len(), usize::from(qualified), "{raw}:{line}");
            for e in registrations {
                assert_eq!(e.source, owner.id);
                assert_eq!(e.kind, "calls");
                assert_eq!(e.provenance, "heuristic");
                let target = nodes.iter().find(|n| n.id == e.target).unwrap();
                assert_eq!(target.name, "GET");
                assert_eq!(target.file_path, "gin.go");
                let method = if raw == "r.GET" {
                    "func (e *Engine) GET("
                } else {
                    "func(r *RouterGroup) GET("
                };
                let expected_line =
                    library.lines().position(|l| l.contains(method)).unwrap() as u32 + 1;
                assert_eq!(target.start_line, expected_line, "{raw}:{line}");
            }
            let dispatched = s
                .files
                .iter()
                .flat_map(|f| &f.edges)
                .filter(|e| {
                    e.metadata["synthesizedBy"] == "gin-middleware-chain"
                        && e.metadata["registeredAt"] == format!("examples/main.go:{line}")
                })
                .collect::<Vec<_>>();
            assert_eq!(dispatched.len(), usize::from(qualified), "{handler}:{line}");
            for e in dispatched {
                let source = nodes.iter().find(|n| n.id == e.source).unwrap();
                let next_line = library
                    .lines()
                    .position(|l| l.contains("func (c *Context) Next("))
                    .unwrap() as u32
                    + 1;
                assert_eq!(
                    (
                        source.name.as_str(),
                        source.file_path.as_str(),
                        source.start_line
                    ),
                    ("Next", "gin.go", next_line)
                );
                assert_eq!(e.provenance, "heuristic");
                let target = nodes.iter().find(|n| n.id == e.target).unwrap();
                assert_eq!(target.name, handler);
                assert_eq!(target.file_path, "examples/main.go");
                assert_eq!(e.metadata["registrationVerified"], false);
            }
        }
        let mut fresh = Store::memory().unwrap();
        facts(&mut fresh, p);
        assert_eq!(s, fresh.snapshot("test").unwrap().unwrap());
        assert!(!index(db, p, "test", &Default::default()).unwrap().published);
        s
    };
    let mut store = Store::memory().unwrap();
    let positive = check(&mut store, false);
    let changed = SOURCE
        .replace("if toggle {}", "if toggle { r = g.New() }")
        .replace("if toggle { }", "if toggle { grp = r.Group(\"/v2\") }");
    put(p, "examples/main.go", &changed);
    let negative = check(&mut store, true);
    assert_ne!(negative.revision, positive.revision);
    put(p, "examples/main.go", SOURCE);
    assert_eq!(check(&mut store, false), positive);
}
