//! Model the native notification stream without requiring an event backend per OS.
use super::changes;
use notify::{
    event::{AccessKind, AccessMode, Flag},
    Error, Event, EventKind,
};
use std::path::Path;
#[test]
fn watcher_ignores_its_own_outputs_and_reads_but_recovers_from_rescan_signals() {
    let root = Path::new("/project");
    let db = root.join(".state/graph");
    let events = [
        (
            EventKind::Access(AccessKind::Read),
            vec!["/project/src/b.rs"],
            false,
        ),
        (
            EventKind::Access(AccessKind::Close(AccessMode::Write)),
            vec!["/project/src/b.rs"],
            true,
        ),
        (EventKind::Other, vec![], true),
        (EventKind::Other, vec!["/project"], true),
        (EventKind::Other, vec!["/another-project/x.rs"], false),
        (
            EventKind::Other,
            vec![
                "/project/.state/graph",
                "/project/.state/graph-shm",
                "/project/.state/graph-wal",
                "/project/.state/graph-journal",
                "/project/.state/graph.writer.lock",
            ],
            false,
        ),
        (
            EventKind::Other,
            vec![
                "/project/target/a",
                "/project/node_modules/a",
                "/project/.spannercg/db",
                "/project/.git/objects/x",
            ],
            false,
        ),
        (
            EventKind::Other,
            vec!["/project/.git/index", "/project/src/x.rs"],
            true,
        ),
        (EventKind::Other, vec!["/project/.git/HEAD"], true),
        (
            EventKind::Other,
            vec!["/project/.git/refs/heads/topic"],
            true,
        ),
    ];
    for (kind, paths, expected) in events {
        let mut msg = Event::new(kind);
        for path in paths {
            msg = msg.add_path(path.into());
        }
        assert_eq!(changes(Ok(msg), root, &db), expected);
    }
    assert!(changes(
        Ok(Event::new(EventKind::Access(AccessKind::Read)).set_flag(Flag::Rescan)),
        root,
        &db
    ));
    assert!(changes(
        Err(Error::generic("notification queue overflow")),
        root,
        &db
    ));
}

#[test]
fn signals_name_only_eligible_in_checkout_paths_and_keep_gap_distinct_from_no_event() {
    let root = Path::new("/x/team");
    let db = Path::new("/x/team/state.db");
    let mut names = vec![];
    let msg = Event::new(EventKind::Other)
        .add_path("/x/other/private.ts".into())
        .add_path("/x/team/.spannercg/graph".into())
        .add_path("/x/team/../other/key".into())
        .add_path("/x/team/src/code.ts".into());
    super::observations(Ok(msg), root, db, |p| names.push(p.map(Path::to_owned)));
    assert_eq!(names, vec![Some("src/code.ts".into())]);
    super::observations(Err(Error::generic("overflow")), root, db, |p| {
        names.push(p.map(Path::to_owned))
    });
    assert_eq!(names.last(), Some(&None));
}

#[cfg(unix)]
#[test]
fn replacement_is_refused_before_any_graph_revision_is_created() {
    use super::{directory_identity, publish, HeldRoot, Store};
    use std::fs;
    let t = tempfile::tempdir().unwrap();
    let repo = t.path().join("repo");
    fs::create_dir(&repo).unwrap();
    let expected = directory_identity(&repo).unwrap();
    let original = HeldRoot::open(&repo, true).unwrap();
    fs::rename(&repo, t.path().join("previous")).unwrap();
    fs::create_dir(&repo).unwrap();
    fs::write(repo.join("a.ts"), "export const unauthorized = 1;").unwrap();
    let current = HeldRoot::open(&repo, true).unwrap();
    let mut store = Store::memory().unwrap();
    for h in [&original, &current] {
        let error = publish(
            &mut store,
            &repo,
            h,
            expected,
            "r",
            &Default::default(),
            None,
        )
        .unwrap_err();
        assert!(error.to_string().contains("directory identity changed"));
        assert!(store.revision("r").unwrap().is_none());
    }
    let fresh = directory_identity(&repo).unwrap();
    let (result, full) = publish(
        &mut store,
        &repo,
        &current,
        fresh,
        "r",
        &Default::default(),
        None,
    )
    .unwrap();
    assert!(full && result["published"] == true);
    assert_eq!(
        store.revision("r").unwrap().as_deref(),
        result["revision"].as_str()
    );
}
