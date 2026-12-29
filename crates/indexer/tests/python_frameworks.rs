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
fn legacy_django_urlconf_reports_the_original_include_as_a_static_file_dependency() {
    // Exact pinned extraction.test.ts L5935 inputs. Django 4.0 removed url();
    // this tests source navigation, not a claim that the original fixture runs.
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    put(root, "requirements.txt", "django==4.0\n");
    put(root, "app/__init__.py", "");
    put(
        root,
        "app/views.py",
        "def home(request):\n    return None\n",
    );
    put(root, "app/urls.py", "from django.conf.urls import url\nfrom . import views\nurlpatterns = [url(r'^$', views.home)]\n");
    put(root, "urls.py", "from django.conf.urls import include, url\nurlpatterns = [url(r'^app/', include('app.urls'))]\n");

    let mut store = Store::memory().unwrap();
    let s = scan(&mut store, root);
    let links = rows(&s, "django");
    assert_eq!(links["^app/"], ["imports:app/urls.py:urls.py"]);
    assert!(
        !links.contains_key("^$"),
        "non-include legacy views are out of scope"
    );
    let deps = |st: &Store| {
        st.query(
            Some("r"),
            "node",
            &serde_json::json!({"file":"app/urls.py","symbols":true}),
        )
        .unwrap()["localDependentFiles"]
            .clone()
    };
    assert_eq!(deps(&store), serde_json::json!(["urls.py"]));
    assert!(
        !index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );

    put(root, "requirements.txt", "django==3.2\n");
    put(root, "urls.py", "from django.conf.urls import url as route, include as nest\nurlpatterns=[route('child', nest('app.urls'))]\n");
    let alias = scan(&mut store, root);
    assert_eq!(
        rows(&alias, "django")["child"],
        ["imports:app/urls.py:urls.py"]
    );
    assert_eq!(alias, scan(&mut Store::memory().unwrap(), root));
}

#[test]
fn legacy_django_urlconf_requires_both_bindings_and_one_local_module() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let mut store = Store::memory().unwrap();
    put(root, "app/urls.py", "urlpatterns=[]\n");
    let literal = "urlpatterns = [url('child', include('app.urls'))]";
    for (imports, expr) in [
        ("from django.conf.urls import url", literal),
        ("from django.conf.urls import url\nfrom django.urls import include", literal),
        ("from django.urls import re_path as url\nfrom django.conf.urls import include", literal),
        ("from django.conf.urls import url\nimport django.urls as urls", "urlpatterns=[url('child', urls.include('app.urls'))]"),
        ("import django.conf.urls as urls", "urlpatterns=[urls.url('child', urls.include('app.urls'))]"),
        (
            "from django.conf.urls import url\nfrom fake import include",
            literal,
        ),
        (
            "from fake import url\nfrom django.conf.urls import include",
            literal,
        ),
        (
            "from django.conf.urls import url, include\ninclude = other",
            literal,
        ),
        (
            "from django.conf.urls import url, include\ndef url(*args): pass",
            literal,
        ),
        (
            "from django.conf.urls import url, include",
            "urlpatterns=[include('app.urls')]",
        ),
        (
            "from django.conf.urls import url, include",
            "urlpatterns=[url('child',include(dynamic))]",
        ),
    ] {
        put(root, "urls.py", &format!("{imports}\n{expr}\n"));
        assert!(
            rows(&scan(&mut store, root), "django")
                .values()
                .all(Vec::is_empty),
            "unproven URLconf include: {imports} {expr}"
        );
    }

    put(
        root,
        "urls.py",
        &format!("from django.conf.urls import url, include\n{literal}\n"),
    );
    let candidate = |st: &mut Store| rows(&scan(st, root), "django")["child"].clone();
    assert_eq!(candidate(&mut store), ["imports:app/urls.py:urls.py"]);
    put(root, "app/urls/__init__.py", "");
    assert!(candidate(&mut store).is_empty());
    fs::remove_file(root.join("app/urls/__init__.py")).unwrap();
    fs::remove_file(root.join("app/urls.py")).unwrap();
    assert!(candidate(&mut store).is_empty());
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

#[test]
fn explicit_route_fragments_are_bounded_source_sites_not_authenticated_bindings() {
    use cg_indexer::route_candidates::inspect;
    let src = "urlpatterns = [path('🦊', A.as_view()), path('😀', alias.view)]\n";
    let c = inspect("django", "app/urls.py", src).unwrap();
    assert_eq!(
        c.nodes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(),
        ["🦊", "😀"]
    );
    for (r, spelling, search) in [
        (&c.references[0], "A", "A.as_view"),
        (&c.references[1], "view", "view)]"),
    ] {
        assert_eq!(r.reference_name, spelling);
        assert!(r.candidates.is_empty());
        assert_eq!(r.line, 1);
        assert_eq!(
            r.column,
            src[..src.find(search).unwrap()].encode_utf16().count() as u32
        );
        let n = c.nodes.iter().find(|n| n.id == r.from_node_id).unwrap();
        assert_eq!(n.metadata["scope"], "syntaxCandidate");
        assert_eq!(n.metadata["registrationVerified"], false);
    }
    let raw = "@fake.route('/x',methods=['GET','POST'])\n@wrap\ndef f(): pass\n";
    let c = inspect("flask", "app.py", raw).unwrap();
    assert_eq!(
        c.nodes[0].metadata["methods"],
        serde_json::json!(["GET", "POST"])
    );
    assert_eq!(c.references[0].reference_name, "f");
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "app.py", raw);
    assert!(rows(&scan(&mut Store::memory().unwrap(), t.path()), "flask").is_empty());
    for src in [
        "@make().get('/x')\ndef f(): pass\n",
        "@r.get(f'/{user}')\ndef f(): pass\n",
        "@r.get('/x',**opts)\ndef f(): pass\n",
        "@r.get('/x')\ndef broken(:\n",
        "def wrapper():\n @r.get('/x')\n def nested():pass\n",
    ] {
        assert!(
            inspect("fastapi", "main.py", src).unwrap().nodes.is_empty(),
            "{src}"
        );
    }
    for src in [
        "urlpatterns=[path('x', make().handler)]",
        "urlpatterns=[path('x', lambda x:x)]",
        "other=[path('x', view)]",
        "urlpatterns=[path('x', include(dynamic))]",
    ] {
        assert!(
            inspect("django", "urls.py", src).unwrap().nodes.is_empty(),
            "{src}"
        );
    }
    assert!(inspect("play", "../conf/routes", "").is_err());
    assert!(inspect("other", "f.py", "").is_err());
    assert!(inspect("astro", "src/pages/a.astro", &"x".repeat(1024 * 1024 + 1)).is_err());
    assert!(inspect(
        "flask",
        "app.py",
        &format!("{}def f(): pass\n", "@bp.route('/x')\n".repeat(1025))
    )
    .is_err());
}
#[test]
fn astro_path_convention_requires_direct_package_and_top_level_endpoint_and_retracts() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    put(p, "package.json", r#"{"dependencies":{"astro":"^5.3.2"}}"#);
    for file in [
        "src/pages/index.astro",
        "src/pages/blog/[slug].astro",
        "src/pages/blog/new.astro",
        "src/pages/hidden/_x.astro",
        "src/pages/dupe.astro",
        "src/pages/dupe/index.astro",
        "src/pages/user/[x].astro",
        "src/pages/user/[other].astro",
        "packages/sibling/src/pages/about.astro",
        "packages/leaf/src/pages/inherited.astro",
        "alias/src/pages/fake.astro",
    ] {
        put(p, file, "<main></main>\n");
    }
    put(
        p,
        "packages/sibling/package.json",
        r#"{"name":"not-astro"}"#,
    );
    put(
        p,
        "alias/package.json",
        r#"{"dependencies":{"astro":"npm:other@1"}}"#,
    );
    put(
        p,
        "src/pages/feed.xml.ts",
        "export function GET(){return 1}\n",
    );
    put(
        p,
        "src/pages/default.ts",
        "export default function GET(){return 1}\n",
    );
    put(
        p,
        "src/pages/nested.js",
        "export function outer() {function GET(){return 1}; return GET()}\n",
    );
    put(p, "src/pages/empty.ts", "export const POST = 1;\n");
    put(
        p,
        "src/pages/vite.config.ts",
        "export function GET() {return 1}\n",
    );
    for (name, version) in [("overlong", "1.2.3.4"), ("zero", "01.2.3"), ("wild", "^*")] {
        put(
            p,
            &format!("{name}/package.json"),
            &format!(r#"{{"dependencies":{{"astro":"{version}"}}}}"#),
        );
        put(p, &format!("{name}/src/pages/no.astro"), "");
    }
    #[cfg(unix)]
    {
        put(
            p,
            "alias-manifest.json",
            r#"{"dependencies":{"astro":"1.0.0"}}"#,
        );
        put(p, "linked/src/pages/no.astro", "");
        fs::hard_link(p.join("alias-manifest.json"), p.join("linked/package.json")).unwrap();
    }
    let mut store = Store::memory().unwrap();
    let first = scan(&mut store, p);
    let names = rows(&first, "astro");
    assert_eq!(
        names.keys().map(String::as_str).collect::<Vec<_>>(),
        ["/", "/blog/:slug", "/blog/new", "/feed.xml"]
    );
    assert!(names.values().all(Vec::is_empty));
    assert_eq!(first.revision, scan(&mut store, p).revision);
    put(
        p,
        "astro.config.mjs",
        "export default { srcDir: 'elsewhere' }\n",
    );
    let configured = scan(&mut store, p);
    assert_ne!(configured.revision, first.revision);
    assert!(rows(&configured, "astro").is_empty());
    fs::remove_file(p.join("astro.config.mjs")).unwrap();
    put(p, "package.json", r#"{"dependencies":{}}"#);
    let unregistered = scan(&mut store, p);
    assert_ne!(unregistered.revision, first.revision);
    assert!(rows(&unregistered, "astro").is_empty());
}
