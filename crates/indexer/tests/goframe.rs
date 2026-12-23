use cg_core::Store;
use cg_indexer::index;
use std::{fs, path::Path};
use tempfile::tempdir;
fn put(d: &Path, p: &str, s: &str) {
    let p = d.join(p);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(
        p,
        format!(
            "{s}
"
        ),
    )
    .unwrap()
}
#[test]
fn route_to_handler_uses_import_identity_and_only_input_type() {
    let d = tempdir().unwrap();
    put(
        d.path(),
        "go.mod",
        "module example.com/app
require github.com/gogf/gf/v2 v2.7.0
",
    );
    for module in ["cash", "order"] {
        put(
            d.path(),
            &format!("api/{module}/req.go"),
            &format!(
                r#"package requests
import meta "github.com/gogf/gf/v2/frame/g"
type ListReq struct {{meta.Meta `path:"/{module}/list" method:"get"`}}
type OrphanReq struct {{meta.Meta `path:"/{module}/orphan"`}}
type ListRes struct {{meta.Meta `mime:"text/plain"`}}
"#
            ),
        );
        put(
            d.path(),
            &format!("handlers/{module}/h.go"),
            &format!(
                "package controller
import ctx \"context\"
import v \"example.com/app/api/{module}\"
type C struct{{}}
func (*C) Find(c ctx.Context,r *v.ListReq) (*v.ListRes,error) {{return nil,nil}}
func (*C) Grouped(a,b ctx.Context,r *v.OrphanReq) (*v.ListRes,error) {{return nil,nil}}
func (*C) NonHandler(r *v.OrphanReq) {{}}
func (*C) Response() *v.OrphanReq {{return nil}}
"
            ),
        );
    }
    put(
        d.path(),
        "decoy/no.go",
        "package decoy
import g \"evil.test/similar/frame/g\"
type Wrong struct {g.Meta `path:\"/not-real\"`}",
    );
    let mut st = Store::memory().unwrap();
    let check = |st: &mut Store, cash: usize| {
        index(st, d.path(), "gf", &Default::default()).unwrap();
        let s = st.snapshot("gf").unwrap().unwrap();
        let routes = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .filter(|n| n.kind == "route")
            .collect::<Vec<_>>();
        assert_eq!(routes.len(), 4);
        for r in routes {
            let edges = s
                .files
                .iter()
                .flat_map(|f| &f.edges)
                .filter(|e| e.source == r.id && e.metadata["synthesizedBy"] == "goframe-route")
                .collect::<Vec<_>>();
            let expected = if r.name == "GET /order/list" {
                1
            } else if r.name == "GET /cash/list" {
                cash
            } else {
                0
            };
            assert_eq!(edges.len(), expected, "{}", r.name);
            for e in edges {
                assert_eq!(e.metadata["registrationVerified"], false);
                assert!(e.metadata["declaredAt"].is_string());
                assert!(
                    s.files
                        .iter()
                        .flat_map(|f| &f.nodes)
                        .any(|n| n.id == e.target
                            && n.name == "Find"
                            && n.file_path.contains(if r.name.contains("/cash/") {
                                "handlers/cash/"
                            } else {
                                "handlers/order/"
                            }))
                );
            }
        }
    };
    check(&mut st, 1);
    put(d.path(),"handlers/extra/h.go","package extra
import \"context\"
import \"example.com/app/api/cash\"
type Other struct{}
func (*Other) Also(ctx context.Context,r *requests.ListReq)(*requests.ListRes,error){return nil,nil}");
    check(&mut st, 0);
}

#[test]
fn reflected_signature_veto_and_late_meta_are_recomputed() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    put(
        p,
        "go.mod",
        "module app
require github.com/gogf/gf/v2 v2.7.0",
    );
    let requests = r#"package req
import g "github.com/gogf/gf/v2/frame/g"
type PingReq struct {
    Count int
    g.Meta `path:"/ping"`
}
type TextRes string
type Result struct{}
type AliasRes = string
type BadRequest struct { g.Meta `path:"/wrong-name"` }
type PointerReq struct { *g.Meta `path:"/ptr"` }
type ExplicitReq struct { Meta g.Meta `path:"/explicit"` }
"#;
    put(p, "req/req.go", requests);
    let valid = r#"package worker
import "context"
import "app/req"
type Worker struct{}
func (*Worker) Ping(c context.Context, r *req.PingReq) (req.TextRes,error){return "",nil}
func (*Worker) Named(c context.Context, r *req.ExplicitReq) (req.TextRes,error){return "",nil}
"#;
    put(p, "worker/worker.go", valid);
    let invalid = r#"
func (*Worker) hidden(c context.Context,r *req.PingReq)(req.TextRes,error){return "",nil}
func (*Worker) Init(c context.Context,r *req.PingReq)(req.TextRes,error){return "",nil}
func (*Worker) Shut(c context.Context,r *req.PingReq)(req.TextRes,error){return "",nil}
func (*Worker) NoResults(c context.Context,r *req.PingReq){}
func (*Worker) WrongName(c context.Context,r *req.PingReq)(*req.Result,error){return nil,nil}
func (*Worker) Aliased(c context.Context,r *req.PingReq)(req.AliasRes,error){return "",nil}
func (*Worker) WrongError(c context.Context,r *req.PingReq)(req.TextRes,string){return "",""}
func (*Worker) WrongShape(c context.Context,r req.PingReq)(req.TextRes,error){return "",nil}
func (*Worker) WrongNameRequest(c context.Context,r *req.BadRequest)(req.TextRes,error){return "",nil}
"#;
    put(p, "worker/worker.go", &format!("{valid}{invalid}"));
    let mut store = Store::memory().unwrap();
    let read = |s: &mut Store| {
        index(s, p, "gf", &Default::default()).unwrap();
        let data = s.snapshot("gf").unwrap().unwrap().files;
        let ns = data
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (n.id.as_str(), n))
            .collect::<std::collections::BTreeMap<_, _>>();
        let mut routes = std::collections::BTreeSet::new();
        let mut pairs = std::collections::BTreeSet::new();
        for n in ns.values().filter(|n| n.kind == "route") {
            routes.insert(n.name.clone());
        }
        for e in data
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["synthesizedBy"] == "goframe-route")
        {
            let (src, dst) = (ns[e.source.as_str()], ns[e.target.as_str()]);
            assert_eq!(e.metadata["registrationVerified"], false);
            pairs.insert((src.name.clone(), dst.name.clone()));
        }
        (routes, pairs)
    };
    let expected = std::collections::BTreeSet::from([
        ("ANY /ping".to_string(), "Ping".to_string()),
        ("ANY /explicit".to_string(), "Named".to_string()),
    ]);
    let (routes, pairs) = read(&mut store);
    assert_eq!(pairs, expected);
    assert!(!routes.contains("ANY /ptr"));
    assert!(routes.contains("ANY /wrong-name"));
    // The complete same-package declaration census includes other files.
    put(
        p,
        "worker/shadow.go",
        "package worker
type error string",
    );
    assert!(read(&mut store).1.is_empty());
    fs::remove_file(p.join("worker/shadow.go")).unwrap();
    put(
        p,
        "req/dupe.go",
        "package req
type PingReq struct{}",
    );
    assert_eq!(
        read(&mut store).1,
        std::collections::BTreeSet::from([("ANY /explicit".into(), "Named".into())])
    );
    fs::remove_file(p.join("req/dupe.go")).unwrap();
    put(p, "shadow/go.mod", "module app");
    put(p, "shadow/req/req.go", requests);
    put(p, "shadow/worker/worker.go", valid);
    let pairs = read(&mut store).1;
    assert_eq!(pairs, expected); // actual root separation (same spellings in both modules)
    assert_eq!(read(&mut store), read(&mut Store::memory().unwrap()));
}

#[test]
fn import_names_use_declared_packages_and_uncertain_handlers_still_compete() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    put(p, "go.mod", "module app");
    let requests = r#"package req
import g "github.com/gogf/gf/v2/frame/g"
type PingReq struct { g.Meta `path:"/ping"` }
type PtrRes *int
type privateRes string
"#;
    put(p, "req/req.go", requests);
    let valid = r#"package worker
import "context"
import "app/req"
type Worker struct{}
func (*Worker) Ping(c context.Context,r *req.PingReq)(req.PtrRes,error){return nil,nil}
"#;
    let mut store = Store::memory().unwrap();
    let facts = |s: &mut Store| {
        index(s, p, "gf", &Default::default()).unwrap();
        let data = s.snapshot("gf").unwrap().unwrap().files;
        let routes: usize = data
            .iter()
            .flat_map(|f| &f.nodes)
            .filter(|n| n.kind == "route" && n.name == "ANY /ping")
            .count();
        let links: usize = data
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["synthesizedBy"] == "goframe-route")
            .count();
        (routes, links)
    };
    put(p, "worker/h.go", valid);
    assert_eq!(facts(&mut store), (1, 1));
    put(
        p,
        "worker/h.go",
        &format!(
            "{valid}\nfunc (*Worker) Invalid(c context.Context,r *req.PingReq)(req.privateRes,error){{return \"\",nil}}"
        ),
    );
    assert_eq!(facts(&mut store), (1, 1));
    put(p, "notcontext/sibling.go", "package context\nconst Mark=1");
    put(
        p,
        "worker/h.go",
        &valid.replace(
            "import \"app/req\"",
            "import \"app/req\"\nimport \"app/notcontext\"\nvar _ = context.Mark",
        ),
    );
    assert_eq!(facts(&mut store), (1, 0));
    put(
        p,
        "worker/h.go",
        &valid.replace(
            "import \"app/req\"",
            "import \"app/req\"\nimport other \"app/notcontext\"\nvar _ = other.Mark",
        ),
    );
    assert_eq!(facts(&mut store), (1, 1));
    put(p, "noterror/alias.go", "package error\nconst Mark=1");
    put(
        p,
        "worker/h.go",
        &valid.replace(
            "import \"app/req\"",
            "import \"app/req\"\nimport \"app/noterror\"\nvar _ = error.Mark",
        ),
    );
    assert_eq!(facts(&mut store), (1, 0));
    put(p, "worker/h.go", valid);
    put(p, "alsog/alias.go", "package g\nconst Mark=1");
    put(
        p,
        "req/req.go",
        &requests.replace(
            "type PingReq",
            "import \"app/alsog\"\nvar _ = g.Mark\ntype PingReq",
        ),
    );
    assert_eq!(facts(&mut store), (0, 0));
    put(p, "req/req.go", requests);
    let contender = valid.replace("package worker", "package other").replace(
        "import \"app/req\"",
        "import \"app/req\"\nimport \"foreign.invalid/noname\"\nvar _ = noname.Mark",
    );
    put(p, "other/h.go", &contender);
    // Unknown default import name must not make a proved alternative unique.
    assert_eq!(facts(&mut store), (1, 0));
    fs::remove_dir_all(p.join("other")).unwrap();
    put(
        p,
        "worker/h.go",
        &valid.replace(
            "import \"app/req\"",
            "import \"app/req\"\nimport \"foreign.invalid/noname\"\nvar _ = noname.Mark",
        ),
    );
    assert_eq!(facts(&mut store), (1, 0));
    put(
        p,
        "worker/h.go",
        &valid.replace(
            "import \"app/req\"",
            "import \"app/req\"\nimport other \"foreign.invalid/noname\"\nvar _ = other.Mark",
        ),
    );
    assert_eq!(facts(&mut store), (1, 1));
    assert_eq!(facts(&mut Store::memory().unwrap()), (1, 1));
}
