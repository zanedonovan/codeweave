use cg_core::{Snapshot, Store};
use cg_indexer::index;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use tempfile::tempdir;
const FIX: &str = include_str!("fixtures/sidekiq_nix.json");
fn put(root: &Path, path: &str, src: &str) {
    let target = root.join(path);
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(target, src).unwrap();
}
type Row = (String, String, String, String, String);
fn rows(s: &Snapshot, pass: &str) -> BTreeSet<Row> {
    let symbols = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect::<BTreeMap<_, _>>();
    let mut res = BTreeSet::new();
    for e in s
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["synthesizedBy"] == pass)
    {
        let (s, t) = (symbols[&e.source], symbols[&e.target]);
        assert_eq!(e.provenance, "heuristic");
        let (key, kind) = if pass == "sidekiq-dispatch" {
            ("via", "calls")
        } else {
            ("optionPath", "references")
        };
        assert_eq!(e.kind, kind);
        assert!(e.line.is_some_and(|l| l >= s.start_line && l <= s.end_line));
        if pass == "sidekiq-dispatch" {
            assert_eq!(
                e.metadata["registeredAt"],
                format!("{}:{}", s.file_path, e.line.unwrap())
            );
        } else {
            assert_eq!(
                e.metadata["registeredAt"],
                format!("{}:{}", t.file_path, t.start_line)
            );
        }
        assert!(
            res.insert((
                s.file_path.clone(),
                s.name.clone(),
                t.file_path.clone(),
                t.name.clone(),
                e.metadata[key].as_str().unwrap().into()
            )),
            "duplicate framework edge"
        );
    }
    res
}
fn row(a: &str, b: &str, c: &str, d: &str, e: &str) -> Row {
    (a.into(), b.into(), c.into(), d.into(), e.into())
}
fn seed(root: &Path) {
    for (p, s) in serde_json::from_str::<BTreeMap<String, String>>(FIX).unwrap() {
        put(root, &p, &s)
    }
}
#[test]
fn ruby_job_dispatch_uses_real_mixins_and_lexical_constants_and_revalidates() {
    let d = tempdir().unwrap();
    seed(d.path());
    let mut db = Store::memory().unwrap();
    index(&mut db, d.path(), "r", &Default::default()).unwrap();
    let s = db.snapshot("r").unwrap().unwrap();
    assert!(s.files.iter().all(|f| f.source.is_none()));
    let got = rows(&s, "sidekiq-dispatch");
    let again = s
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .find(|e| e.metadata["via"] == "Accounts::BillJob")
        .unwrap();
    assert_eq!(
        again.line,
        Some(4),
        "retain the first enqueue, not the last"
    );
    assert_eq!(
        got,
        BTreeSet::from([
            row(
                "app/submit.rb",
                "submit",
                "workers/top.rb",
                "perform",
                "SettlementJob"
            ),
            row(
                "app/submit.rb",
                "submit",
                "workers/accounts.rb",
                "perform",
                "Accounts::BillJob"
            ),
            row(
                "app/submit.rb",
                "submit",
                "workers/audit.rb",
                "perform",
                "Audit::BillJob"
            ),
            row(
                "app/lexical.rb",
                "later",
                "workers/accounts.rb",
                "perform",
                "BillJob"
            )
        ])
    );
    put(
        d.path(),
        "workers/reopened.rb",
        "class SettlementJob\n  def perform(x); end\nend\n",
    );
    index(&mut db, d.path(), "r", &Default::default()).unwrap();
    assert_eq!(
        rows(&db.snapshot("r").unwrap().unwrap(), "sidekiq-dispatch").len(),
        3
    );
    fs::remove_file(d.path().join("workers/audit.rb")).unwrap();
    index(&mut db, d.path(), "r", &Default::default()).unwrap();
    let now = rows(&db.snapshot("r").unwrap().unwrap(), "sidekiq-dispatch");
    assert_eq!(now.len(), 2);
    assert!(now.iter().all(|r| r.2 == "workers/accounts.rb"));
}
#[test]
fn nix_binds_static_paths_not_option_metadata_local_bindings_or_ambiguous_names() {
    let d = tempdir().unwrap();
    seed(d.path());
    let mut db = Store::memory().unwrap();
    index(&mut db, d.path(), "r", &Default::default()).unwrap();
    let s = db.snapshot("r").unwrap().unwrap();
    let got = rows(&s, "nix-option-path");
    let def = "modules/options.nix";
    let app = "modules/app.nix";
    assert!(
        got.contains(&row(
            app,
            "company.billing.jobs.invoice",
            def,
            "jobs",
            "company.billing.jobs"
        )),
        "{got:#?}"
    );
    assert!(got.contains(&row(
        app,
        "company.billing.enabled",
        def,
        "enabled",
        "company.billing.enabled"
    )));
    assert!(got.contains(&row(
        app,
        r#"system.defaults."com.example.b""#,
        def,
        r#"system.defaults."com.example.b""#,
        r#"system.defaults."com.example.b""#
    )));
    assert!(got.contains(&row(
        app,
        "routes.workers.${name}.state",
        def,
        "routes.workers",
        "routes.workers"
    )));
    assert!(got.contains(&row(
        "modules/controls.nix",
        "config.company.billing.enabled",
        def,
        "enabled",
        "company.billing.enabled"
    )));
    assert!(
        !got.iter().any(|r| r.1.contains("contested")
            || r.1.starts_with("secret.")
            || r.1.starts_with("meta.")
            || r.1.contains("com.example.c")
            || (r.0 == "modules/controls.nix" && !r.1.starts_with("config."))),
        "{got:#?}"
    );
    fs::remove_file(d.path().join("modules/ambiguous-b.nix")).unwrap();
    index(&mut db, d.path(), "r", &Default::default()).unwrap();
    let now = rows(&db.snapshot("r").unwrap().unwrap(), "nix-option-path");
    assert!(now.contains(&row(
        "modules/controls.nix",
        "config.company.billing.jobs.contested.key",
        "modules/ambiguous-a.nix",
        "options.company.billing.jobs.contested",
        "company.billing.jobs.contested"
    )));
}
