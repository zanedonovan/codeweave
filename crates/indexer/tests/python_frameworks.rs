//! Whole index cycles on inert Python. Paths refer to declarations, not a running framework.
use cg_core::{Snapshot, Store};
use cg_indexer::index;
use std::{collections::BTreeMap, fs, path::Path};
fn put(root: &Path, path: &str, src: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, src).unwrap();
}
fn scan(store: &mut Store, root: &Path) -> Snapshot {
    index(store, root, "r", &Default::default()).unwrap();
    store.snapshot("r").unwrap().unwrap()
}
fn rows(s: &Snapshot, framework: &str) -> BTreeMap<String, Vec<String>> {
    let nodes = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (n.id.as_str(), n))
        .collect::<BTreeMap<_, _>>();
    let mut result = BTreeMap::new();
    for f in &s.files {
        for n in f
            .nodes
            .iter()
            .filter(|n| n.kind == "route" && n.metadata["framework"] == framework)
        {
            let dest = f
                .edges
                .iter()
                .filter(|e| e.source == n.id && matches!(e.kind.as_str(), "references" | "imports"))
                .map(|e| {
                    let v = nodes[e.target.as_str()];
                    assert_eq!(e.provenance, "heuristic");
                    format!("{}:{}:{}", e.kind, v.file_path, v.name)
                })
                .collect::<Vec<_>>();
            assert!(result.insert(n.name.clone(), dest).is_none());
        }
    }
    result
}
#[test]
fn flask_stacked_rules_bind_only_the_real_router_and_all_explicit_methods() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    put(
        root,
        "app.py",
        r#"from flask import Blueprint as B
import flask as fl
from fake import Flask as NotFlask
bp = B('main', __name__)
a = fl.Flask(__name__)
fake = NotFlask(__name__)
@bp.route('/', methods=['get','POST','GET'])
@bp.route(rule='/index', methods=('GET','POST'))
@login_required
def index(): return 1
@a.post('/new')
def add(): pass
@a.route('/implicit')
def implicit(): pass
@fake.route('/fake')
def nope(): pass
@bp.route('/unknown', methods=mode)
def unknown(): pass
@bp.route('/empty', methods=[])
def blank(): pass
@bp.route('/bad', methods=['GOOD',20])
def bad(): pass
@bp.route(**kwargs)
def dynamic(): pass
@bp.route(f'/{page}')
def interp(): pass
bp = fake
@bp.route('/rebound')
def rebound(): pass
"#,
    );
    let mut st = Store::memory().unwrap();
    let s = scan(&mut st, root);
    let v = rows(&s, "flask");
    assert_eq!(v.len(), 4, "{v:?}");
    for (row, name) in [
        ("GET /", "index"),
        ("GET /index", "index"),
        ("POST /new", "add"),
        ("GET /implicit", "implicit"),
    ] {
        assert_eq!(v[row], [format!("references:app.py:{name}")]);
    }
    for n in s.files[0]
        .nodes
        .iter()
        .filter(|n| ["GET /", "GET /index"].contains(&n.name.as_str()))
    {
        assert_eq!(n.metadata["methods"], serde_json::json!(["GET", "POST"]));
    }
}
#[test]
fn django_constructor_identity_module_scope_kind_and_incremental_edits() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    put(
        root,
        "shop/views.py",
        "class Entry:\n    pass\ndef listing(r): pass\ndef as_class(x): pass\n",
    );
    put(
        root,
        "other/views.py",
        "class Entry:\n    pass\ndef listing(r): pass\n",
    );
    put(root, "shop/child/urls.py", "urlpatterns=[]\n");
    put(
        root,
        "shop/urls.py",
        r#"from django.urls import path as p, re_path, include
from .views import Entry as E, listing as L, as_class
from fake import path as wrong
import shop.views as views
def local_view(r): pass
raw = p('outside', L)
urlpatterns = [
    p('a/', E.as_view()),
    re_path(r'^item/\d+$', views.listing),
    p('', local_view),
    p('included/',include('shop.child.urls')),
    p('wrong-kind/',as_class.as_view()),
    p('external/',foreign),
    p('wrong-call/',E.other()),
    wrong('fake',L),
    p(f'{compute()}',L),
]
urlpatterns += [p('more/',L,name='more')]
p = wrong
urlpatterns += [p('rebound/',L)]
note = "urlpatterns"
"#,
    );
    let mut st = Store::memory().unwrap();
    let s = scan(&mut st, root);
    let v = rows(&s, "django");
    assert_eq!(v.len(), 8, "{v:?}");
    for (key, expected) in [
        ("a/", "references:shop/views.py:Entry"),
        (r"^item/\d+$", "references:shop/views.py:listing"),
        ("", "references:shop/urls.py:local_view"),
        ("included/", "imports:shop/child/urls.py:urls.py"),
        ("more/", "references:shop/views.py:listing"),
    ] {
        assert_eq!(v[key], [expected]);
    }
    for p in ["wrong-kind/", "external/", "wrong-call/"] {
        assert!(v[p].is_empty());
    }
    put(
        root,
        "shop/views.py",
        "class Entry:\n    pass\nEntry = other_cls\ndef listing(r): pass\nlisting = replacement\n",
    );
    let changed = rows(&scan(&mut st, root), "django");
    assert!(changed["a/"].is_empty());
    assert!(changed["more/"].is_empty());
    assert_eq!(changed["included/"].len(), 1);
    fs::remove_file(root.join("shop/child/urls.py")).unwrap();
    let vanished = rows(&scan(&mut st, root), "django");
    assert!(vanished["included/"].is_empty());
}
#[test]
fn django_unknown_url_list_or_rebound_path_never_attaches_to_an_earlier_declaration() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let mut st = Store::memory().unwrap();
    for (prefix, suffix, count) in [
        ("", "urlpatterns = build()", 0),
        ("", "urlpatterns.extend(extra)", 0),
        ("", "alias = urlpatterns\nalias.clear()", 0),
        ("", "urlpatterns = [urls.path('replacement', h)]", 1),
        (
            "",
            "alias = urlpatterns\nalias.clear()\nurlpatterns = [urls.path('replacement', h)]",
            1,
        ),
        ("urls=other", "", 0),
        ("from arbitrary import *", "", 0),
        ("", "urlpatterns = [bad('no',h)]", 0),
    ] {
        put(root,"urls.py",&format!("import django.urls as urls\ndef h(r): pass\n{prefix}\nurlpatterns=[urls.path('original',h)]\n{suffix}\n"));
        let links = rows(&scan(&mut st, root), "django");
        assert_eq!(links.len(), count, "{prefix} {suffix}: {links:?}");
        if count == 1 {
            assert_eq!(links["replacement"], ["references:urls.py:h"]);
        }
    }
}

#[test]
fn django_conflicting_file_package_and_pyi_bindings_never_pick_a_global_namesake() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let mut st = Store::memory().unwrap();
    put(root,"pkg/urls.py","from .views import show\nfrom django.urls import path, include\nurlpatterns=[path('show',show),path('child',include('pkg.other'))]\n");
    put(root, "pkg/views.py", "def show(r): pass\n");
    put(root, "somewhere/views.py", "def show(r): pass\n");
    put(root, "pkg/other.py", "# local urlconf\n");
    let first = rows(&scan(&mut st, root), "django");
    assert_eq!(first["show"], ["references:pkg/views.py:show"]);
    assert_eq!(first["child"], ["imports:pkg/other.py:other.py"]);
    put(root, "pkg/views/__init__.py", "def show(r): pass\n");
    put(root, "pkg/other/__init__.py", "# competing module\n");
    let ambiguous = rows(&scan(&mut st, root), "django");
    assert!(ambiguous["show"].is_empty());
    assert!(ambiguous["child"].is_empty());
    fs::remove_file(root.join("pkg/views.py")).unwrap();
    let only_package = rows(&scan(&mut st, root), "django");
    assert_eq!(
        only_package["show"],
        ["references:pkg/views/__init__.py:show"]
    );
    // Explicit config opts stubs into indexing; they are declarations, not runnable views.
    put(root, "spannercg.json", r#"{"extensions":{"pyi":"python"}}"#);
    put(root, "pkg/views.pyi", "def show(r): ...\n");
    let with_stub = scan(&mut st, root);
    assert!(with_stub.files.iter().any(|f| f.path == "pkg/views.pyi"));
    assert_eq!(
        rows(&with_stub, "django")["show"],
        ["references:pkg/views/__init__.py:show"]
    );
    fs::remove_file(root.join("pkg/views/__init__.py")).unwrap();
    assert!(rows(&scan(&mut st, root), "django")["show"].is_empty());
}
