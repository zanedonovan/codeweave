use cg_core::Store;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
fn dispatch(st: &mut Store, root: &Path) -> BTreeSet<String> {
    cg_indexer::index(st, root, "fixture", &Default::default()).unwrap();
    let s = st.snapshot("fixture").unwrap().unwrap();
    let names: BTreeMap<_, _> = s
        .files
        .iter()
        .flat_map(|f| f.nodes.iter().map(|n| (n.id.clone(), n.name.clone())))
        .collect();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["basis"] == "celery-dispatch")
        .map(|e| names[&e.target].clone())
        .collect()
}
#[test]
fn actual_imported_app_binding_is_required_and_refreshed_on_provider_edits() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let f = |k: &str, v: &str| std::fs::write(p.join(k), v).unwrap();
    std::fs::create_dir(p.join("project")).unwrap();
    f("tasks.py","from project.broker import queue as q\n@q.task(name='run')\ndef run(): pass\nfrom unknown import app\n@app.task\ndef fake(): pass\n");
    f(
        "views.py",
        "from tasks import run, fake\ndef go():\n    run.apply_async()\n    fake.delay()\n",
    );
    let body = "from celery import Celery as Engine\nqueue = Engine('local')\n";
    let mut store = Store::memory().unwrap();
    assert!(dispatch(&mut store, p).is_empty());
    f("project/broker.py", body);
    assert_eq!(dispatch(&mut store, p), BTreeSet::from(["run".into()]));
    f("project/broker.py", &format!("{body}queue = Unknown()\n"));
    assert!(dispatch(&mut store, p).is_empty());
    f("project/broker.py", body);
    f("celery.py", "class Celery: pass\n");
    assert!(dispatch(&mut store, p).is_empty());
    std::fs::remove_file(p.join("celery.py")).unwrap();
    std::fs::create_dir(p.join("project/broker")).unwrap();
    f("project/broker/__init__.py", body);
    assert!(dispatch(&mut store, p).is_empty());
    std::fs::remove_file(p.join("project/broker/__init__.py")).unwrap();
    f(
        "tasks.py",
        "from project.broker import queue as q\nq=Unknown()\n@q.task\ndef run(): pass\n",
    );
    assert!(dispatch(&mut store, p).is_empty());
}
