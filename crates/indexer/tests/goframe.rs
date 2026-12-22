use cg_core::Store;
use cg_indexer::index;
use std::{fs, path::Path};
use tempfile::tempdir;
fn put(d: &Path, p: &str, s: &str) {
    let p = d.join(p);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, format!("{s}\n")).unwrap()
}
#[test]
fn route_to_handler_uses_import_identity_and_only_input_type() {
    let d = tempdir().unwrap();
    put(
        d.path(),
        "go.mod",
        "module example.com/app\nrequire github.com/gogf/gf/v2 v2.7.0\n",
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
type Result struct {{meta.Meta `mime:"text/plain"`}}
"#
            ),
        );
        put(d.path(),&format!("handlers/{module}/h.go"),&format!("package controller\nimport ctx \"context\"\nimport v \"example.com/app/api/{module}\"\ntype C struct{{}}\nfunc (*C) Find(c ctx.Context,r *v.ListReq) (*v.Result,error) {{return nil,nil}}\nfunc (*C) Grouped(a,b ctx.Context,r *v.OrphanReq) (*v.Result,error) {{return nil,nil}}\nfunc (*C) NonHandler(r *v.OrphanReq) {{}}\nfunc (*C) Response() *v.OrphanReq {{return nil}}\n"));
    }
    put(d.path(),"decoy/no.go","package decoy\nimport g \"evil.test/similar/frame/g\"\ntype Wrong struct {g.Meta `path:\"/not-real\"`}");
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
                assert!(s
                    .files
                    .iter()
                    .flat_map(|f| &f.nodes)
                    .any(|n| n.id == e.target
                        && n.name == "Find"
                        && n.file_path.contains(if r.name.contains("/cash/") {
                            "handlers/cash/"
                        } else {
                            "handlers/order/"
                        })));
            }
        }
    };
    check(&mut st, 1);
    put(d.path(),"handlers/extra/h.go","package extra\nimport \"context\"\nimport \"example.com/app/api/cash\"\ntype Other struct{}\nfunc (*Other) Also(ctx context.Context,r *requests.ListReq)(*requests.Result,error){return nil,nil}");
    check(&mut st, 0);
}
