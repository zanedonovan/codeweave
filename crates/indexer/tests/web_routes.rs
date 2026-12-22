use cg_core::Store;
use cg_indexer::index;
use std::fs;
use tempfile::tempdir;
#[test]
fn python_router_decorator_receivers_and_real_function_sites_only() {
    let d = tempdir().unwrap();
    fs::write(
        d.path().join("routes.py"),
        r#"from fastapi import APIRouter as R
import fastapi as fa
a = fa.FastAPI()
r = R(prefix="/private")
@a.get("/one")
@r.post(
    "", status_code=201,
)
async def first(): return True
class Dict:
    def get(self,x): return x
d = Dict()
@d.get("/false")
def no(): return 0
@r.get(f"/{no()}")
def dynamic(): return 1
r = d
@r.get("/rebound")
def rebound(): return 2
"#,
    )
    .unwrap();
    let mut st = Store::memory().unwrap();
    index(&mut st, d.path(), "web", &Default::default()).unwrap();
    let s = st.snapshot("web").unwrap().unwrap();
    let f = &s.files[0];
    let mut names = f
        .nodes
        .iter()
        .filter(|n| n.kind == "route")
        .map(|n| n.name.clone())
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(names, vec!["GET /one", "POST /"]);
    let h = f.nodes.iter().find(|n| n.name == "first").unwrap();
    let edges = f
        .edges
        .iter()
        .filter(|e| e.metadata["framework"] == "fastapi")
        .collect::<Vec<_>>();
    assert_eq!(edges.len(), 2);
    assert!(edges
        .iter()
        .all(|e| e.kind == "references" && e.target == h.id));
}
#[test]
fn celery_requires_an_actual_task_and_the_callers_import_scope() {
    let d = tempdir().unwrap();
    for(p,s) in [
 ("tasks.py","from celery import shared_task as background, Celery\napp = Celery('app')\n@background\ndef save(order): return order\n@app.task()\ndef other(): return True\n@background\ndef stale(): return 1\nstale = replacement\n"),
 ("decoy.py","def shared_task(f): return f\n@shared_task\ndef save(order):return order\n"),
 ("caller.py","from tasks import save as persist, stale\nimport tasks as t\nfrom decoy import save\ndef push(v):\n    persist.delay(v)\n    t.other.apply_async(args=[])\n    save.delay(v)\n    stale.delay()\ndef shadow(persist):\n    persist.delay(1)\ndef local():\n    persist = handler()\n    persist.delay(2)\n")
 ]{fs::write(d.path().join(p),s).unwrap();}
    let mut st = Store::memory().unwrap();
    index(&mut st, d.path(), "cel", &Default::default()).unwrap();
    let s = st.snapshot("cel").unwrap().unwrap();
    let caller = s.files.iter().find(|f| f.path == "caller.py").unwrap();
    let mut pairs = caller
        .edges
        .iter()
        .filter(|e| e.metadata["synthesizedBy"] == "celery-dispatch")
        .map(|e| {
            let from = caller.nodes.iter().find(|n| n.id == e.source).unwrap();
            let dst = s
                .files
                .iter()
                .flat_map(|f| &f.nodes)
                .find(|n| n.id == e.target)
                .unwrap();
            assert_eq!(dst.file_path, "tasks.py");
            assert_eq!(e.kind, "calls");
            (from.name.as_str(), dst.name.as_str())
        })
        .collect::<Vec<_>>();
    pairs.sort();
    assert_eq!(
        pairs,
        vec![("push", "other"), ("push", "save")],
        "native refs: {:?}, declarations: {:?}",
        caller
            .references
            .iter()
            .map(|r| (&r.reference_name, r.line))
            .collect::<Vec<_>>(),
        s.files
            .iter()
            .flat_map(|f| &f.nodes)
            .filter(|n| n.kind == "function")
            .map(|n| (&n.name, &n.metadata))
            .collect::<Vec<_>>()
    );
}

mod grounded_http_construction;
