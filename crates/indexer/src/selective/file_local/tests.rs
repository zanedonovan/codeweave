use super::*;
use std::{collections::BTreeSet, fs};

fn fixture() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join("nested")).unwrap();
    fs::create_dir(t.path().join("unselected")).unwrap();
    fs::write(t.path().join("app.yaml"), "name: test\n").unwrap();
    fs::write(t.path().join("nested/view.twig"), "{{ title }}\n").unwrap();
    fs::write(
        t.path().join("application.properties"),
        "server.port=8080\n",
    )
    .unwrap();
    fs::write(
        t.path().join("unselected/broken.ts"),
        "function broken( {\n",
    )
    .unwrap();
    let huge = fs::File::create(t.path().join("unselected/huge.yaml")).unwrap();
    huge.set_len(crate::corpus::SOURCE_LIMIT + 1).unwrap();
    t
}
fn root(t: &tempfile::TempDir) -> (File, PathBuf) {
    let p = t.path().canonicalize().unwrap();
    (File::open(&p).unwrap(), p)
}

#[test]
fn acquisition_reads_only_selected_paths_and_never_lists() {
    let t = fixture();
    let (fd, p) = root(&t);
    let mut trace = vec![];
    let selected = vec![
        "app.yaml".into(),
        "nested/view.twig".into(),
        "application.properties".into(),
    ];
    let prepared = prepare_observed(fd, &p, &selected, &mut |event| trace.push(event)).unwrap();
    let expected = BTreeSet::from([
        "app.yaml".to_owned(),
        "nested/view.twig".to_owned(),
        "application.properties".to_owned(),
    ]);
    let reads = trace
        .iter()
        .filter_map(|e| {
            if let Access::Read(path) = e {
                Some(path.clone())
            } else {
                None
            }
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(reads, expected);
    assert!(trace.iter().all(|e| match e {
        Access::Read(path) => expected.contains(path),
        Access::Open(path) => expected.contains(path) || path == "nested" || path.is_empty(),
        Access::List(_) => false,
    }));
    assert_eq!(prepared.files().len(), 3);
    assert!(prepared.files().iter().all(|f| f.source.is_none()));
    assert!(prepared
        .files()
        .iter()
        .any(|f| f.path == "application.properties" && f.nodes.len() == 1));
    let mut again = vec![];
    prepared
        .verify_observed(&mut |event| again.push(event))
        .unwrap();
    assert!(again
        .iter()
        .any(|e| matches!(e,Access::Read(path) if path=="app.yaml")));
    assert!(again.iter().all(|e| match e {
        Access::Read(path) => expected.contains(path),
        Access::Open(path) => expected.contains(path) || path == "nested" || path.is_empty(),
        Access::List(_) => false,
    }));
}

#[test]
fn admission_denies_alias_unsupported_and_policy_before_body_read() {
    let t = fixture();
    let (fd, p) = root(&t);
    fs::create_dir(p.join("NODE_MODULES")).unwrap();
    fs::write(p.join("NODE_MODULES/x.yaml"), "x: 1\n").unwrap();
    for bad in [
        "NODE_MODULES/x.yaml",
        "app.YAML",
        "conf/routes",
        "unselected/broken.ts",
        "../app.yaml",
    ] {
        let mut trace = vec![];
        assert!(prepare_observed(
            fd.try_clone().unwrap(),
            &p,
            &["app.yaml".into(), bad.into()],
            &mut |e| trace.push(e)
        )
        .is_err());
        assert!(
            !trace.iter().any(|e| matches!(e, Access::Read(_))),
            "{bad} read source before admission"
        );
    }
    fs::hard_link(p.join("app.yaml"), p.join("alias.yaml")).unwrap();
    let mut trace = vec![];
    assert!(prepare_observed(
        fd.try_clone().unwrap(),
        &p,
        &["app.yaml".into(), "alias.yaml".into()],
        &mut |e| trace.push(e)
    )
    .is_err());
    assert!(!trace.iter().any(|e| matches!(e, Access::Read(_))));
    fs::remove_file(p.join("alias.yaml")).unwrap();
    fs::write(p.join("nested/.gitignore"), "*.twig\n").unwrap();
    let mut trace = vec![];
    assert!(prepare_observed(
        fd,
        &p,
        &["app.yaml".into(), "nested/view.twig".into()],
        &mut |e| trace.push(e)
    )
    .is_err());
    assert!(!trace.iter().any(|e| matches!(e, Access::Read(_))));
}

#[test]
fn final_fence_rejects_same_length_edit_replaced_ancestor_and_selected_body() {
    let t = fixture();
    let (fd, p) = root(&t);
    let s = vec!["app.yaml".into(), "nested/view.twig".into()];
    let prepared = prepare_observed(fd, &p, &s, &mut |_| {}).unwrap();
    fs::write(p.join("app.yaml"), "name: rest\n").unwrap();
    assert!(prepared.verify().is_err());
    let (fd, p) = root(&t);
    let prepared = prepare_observed(fd, &p, &s, &mut |_| {}).unwrap();
    fs::rename(p.join("nested"), p.join("moved")).unwrap();
    fs::create_dir(p.join("nested")).unwrap();
    fs::write(p.join("nested/view.twig"), "{{ title }}\n").unwrap();
    assert!(prepared.verify().is_err());
    let (fd, p) = root(&t);
    fs::write(p.join("app.yaml"), "x: [\n").unwrap();
    assert!(prepare_observed(fd, &p, &s, &mut |_| {}).is_err());
}
