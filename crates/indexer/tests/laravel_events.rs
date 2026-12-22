//! Original pinned PHP fixture plus import, container, project-boundary, and warm-update controls.
use cg_core::Store;
use cg_indexer::index;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use tempfile::tempdir;
const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/laravel_fixture");
fn write(dir: &Path, f: &str, s: &str) {
    let p = dir.join(f);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap()
}
fn copy(root: &Path, from: &Path, p: &Path) {
    for f in fs::read_dir(from).unwrap() {
        let f = f.unwrap().path();
        if f.is_dir() {
            copy(root, &f, p)
        } else {
            write(
                p,
                &f.strip_prefix(root).unwrap().to_string_lossy(),
                &fs::read_to_string(&f).unwrap(),
            );
        }
    }
}
fn fixture(p: &Path) {
    copy(Path::new(FIX), Path::new(FIX), p)
}
fn facts(s: &mut Store, p: &Path) -> BTreeSet<(String, String, String)> {
    index(s, p, "r", &Default::default()).unwrap();
    let fs = s.snapshot("r").unwrap().unwrap().files;
    let ns: BTreeMap<_, _> = fs
        .iter()
        .flat_map(|f| {
            f.nodes
                .iter()
                .map(|n| (n.id.clone(), (f.path.as_str(), n.name.as_str())))
        })
        .collect();
    fs.iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["synthesizedBy"] == "laravel-event")
        .map(|e| {
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.kind, "calls");
            assert!(e.column.is_some());
            assert_eq!(ns[&e.target].1, "handle");
            assert_eq!(
                e.metadata["registeredAt"],
                format!("{}:{}", ns[&e.source].0, e.line.unwrap())
            );
            assert_eq!(e.metadata["dispatchAt"], e.metadata["registeredAt"]);
            (
                ns[&e.source].1.into(),
                ns[&e.target].0.into(),
                e.metadata["eventType"].as_str().unwrap().into(),
            )
        })
        .collect()
}
const MAPPED: &str = "app/Providers/EventServiceProvider.php";
const SENDER: &str = "app/Services/SongService.php";
const LOVE: &str = "app/Listeners/LoveTrack.php";
fn baseline() -> BTreeSet<(String, String, String)> {
    [
        ("like", "LoveTrack", "SongLiked"),
        ("deleteSongs", "PruneLibrary", "LibraryChanged"),
        ("scan", "WriteScanLog", "ScanDone"),
        ("scan", "DeleteStale", "ScanDone"),
        ("ownerTest", "SendsTestNotification", "OwnerTest"),
        ("userTest", "SendsTestNotification", "UserTest"),
    ]
    .into_iter()
    .map(|(a, b, e)| {
        (
            a.into(),
            format!("app/Listeners/{b}.php"),
            format!("App\\Events\\{e}"),
        )
    })
    .collect()
}
#[test]
fn original_fixture_six_then_remove_provider_retype_listener_and_reject_wrong_manifest() {
    let t = tempdir().unwrap();
    let p = t.path();
    fixture(p);
    let mut s = Store::memory().unwrap();
    let original = baseline();
    assert_eq!(facts(&mut s, p), original);
    write(
        p,
        "composer.json",
        r#"{"require":{"laravel/framework":"^12"}}"#,
    );
    fs::remove_file(p.join(MAPPED)).unwrap();
    let typed: BTreeSet<_> = original
        .iter()
        .filter(|(a, _, _)| a != "deleteSongs")
        .cloned()
        .collect();
    assert_eq!(facts(&mut s, p), typed);
    let keep = fs::read_to_string(p.join(LOVE)).unwrap();
    write(
        p,
        LOVE,
        &keep.replace("App\\Events\\SongLiked", "Other\\Events\\SongLiked"),
    );
    assert_eq!(
        facts(&mut s, p),
        typed
            .iter()
            .filter(|(a, _, _)| a != "like")
            .cloned()
            .collect()
    );
    write(
        p,
        "composer.json",
        r#"{"require":{"symfony/event-dispatcher":"*"},"require-dev":{"laravel/framework":"*"},"description":"laravel/framework"}"#,
    );
    assert!(facts(&mut s, p).is_empty());
}
#[test]
fn unrelated_fqns_duplicate_owners_and_shadowed_helpers_are_never_dispatch() {
    let t = tempdir().unwrap();
    let p = t.path();
    fixture(p);
    let mut s = Store::memory().unwrap();
    let producer = fs::read_to_string(p.join(SENDER)).unwrap();
    write(
        p,
        SENDER,
        &producer
            .replace(
                "use App\\Events\\SongLiked;",
                "use App\\Events\\SongLiked as Song;",
            )
            .replace("new SongLiked(", "new Song("),
    );
    assert_eq!(facts(&mut s, p), baseline());
    write(
        p,
        "app/Other/Shadow.php",
        "<?php namespace App\\Services; function event($x) { return 1; }",
    );
    assert!(facts(&mut s, p).is_empty());
    fs::remove_file(p.join("app/Other/Shadow.php")).unwrap();
    write(
        p,
        SENDER,
        &producer.replace(
            "use App\\Events\\SongLiked;",
            "use function Vendor\\custom as event; use App\\Events\\SongLiked;",
        ),
    );
    assert!(facts(&mut s, p).is_empty());
    write(p, SENDER, &producer);
    write(
        p,
        "app/Fake/Double.php",
        "<?php namespace App\\Events; class SongLiked {}",
    );
    let no_like: BTreeSet<_> = baseline()
        .into_iter()
        .filter(|(a, _, _)| a != "like")
        .collect();
    assert_eq!(facts(&mut s, p), no_like);
    fs::remove_file(p.join("app/Fake/Double.php")).unwrap();
    write(
        p,
        "app/Fake/DuplicateListener.php",
        "<?php namespace App\\Listeners; class LoveTrack { public function handle($e) {} }",
    );
    assert_eq!(facts(&mut s, p), no_like);
    write(p, "helpers.php", "<?php function event($x) {return 1;}");
    assert!(facts(&mut s, p).is_empty());
}
#[test]
fn names_in_different_apps_and_non_laravel_syntax_cannot_be_joined() {
    let t = tempdir().unwrap();
    let p = t.path();
    let a = p.join("alpha");
    let b = p.join("beta");
    fixture(&a);
    fixture(&b);
    let mut s = Store::memory().unwrap();
    fs::remove_file(b.join(SENDER)).unwrap();
    fs::remove_file(a.join(LOVE)).unwrap();
    let x = facts(&mut s, p);
    assert_eq!(x.len(), 5);
    assert!(x
        .iter()
        .all(|(a, b, _)| a != "like" && b.starts_with("alpha/")));
    let producer = r#"<?php namespace App\Services;
 use App\Events\ScanDone;
 class SongService {
   function nj(){ dispatch(new ScanDone()); }
   function nj2(){ ScanDone::dispatch(); }
   function method($bus){ $bus->event(new ScanDone()); }
   function lookup($e){ event($e); }
   function quoted(){ return 'event(new ScanDone())'; }
   function closure(){ return function(){ event(new ScanDone()); }; }
   function other(){ Other\event(new ScanDone()); }
 }
 "#;
    write(&a, SENDER, producer);
    assert!(facts(&mut s, p).is_empty());
}
#[test]
fn provider_mapping_requires_accessible_compatible_handler_and_real_property() {
    let t = tempdir().unwrap();
    let p = t.path();
    fixture(p);
    let mut s = Store::memory().unwrap();
    write(
        p,
        "composer.json",
        r#"{"require":{"laravel/framework":"^12"}}"#,
    );
    let h = "app/Listeners/PruneLibrary.php";
    let listener = fs::read_to_string(p.join(h)).unwrap();
    for invalid in [
        listener.replace("public function", "private function"),
        listener.replace("handle()", "handle(\\App\\Events\\SongLiked $wrong)"),
    ] {
        write(p, h, &invalid);
        assert!(!facts(&mut s, p).iter().any(|(a, _, _)| a == "deleteSongs"));
    }
    write(p, h, &listener);
    let provider = fs::read_to_string(p.join(MAPPED)).unwrap();
    write(
        p,
        MAPPED,
        &provider.replace("protected $listen", "protected $other"),
    );
    assert!(!facts(&mut s, p).iter().any(|(a, _, _)| a == "deleteSongs"));
    write(
        p,
        MAPPED,
        &provider.replace(
            "class EventServiceProvider {",
            "class EventServiceProvider extends FakeProvider {",
        ),
    );
    assert!(!facts(&mut s, p).iter().any(|(a, _, _)| a == "deleteSongs"));
    write(p, MAPPED, &provider);
    assert_eq!(facts(&mut s, p), baseline());
}

#[test]
fn config_only_changes_are_reindexed_and_nested_nearest_manifests_do_not_leak() {
    let t = tempdir().unwrap();
    let p = t.path();
    let aa = p.join("monorepo/alpha");
    let bb = p.join("monorepo/beta");
    fixture(&aa);
    fixture(&bb);
    let mut s = Store::memory().unwrap();
    write(
        p,
        "composer.json",
        r#"{"require":{"laravel/framework":"^12"}}"#,
    );
    assert_eq!(facts(&mut s, p).len(), 12);
    let start = s.revision("r").unwrap().unwrap();
    write(
        p,
        "monorepo/alpha/composer.json",
        r#"{"require":{"another/framework":"^1"}}"#,
    );
    let after = facts(&mut s, p);
    assert_eq!(after.len(), 6);
    assert!(after
        .iter()
        .all(|(_, p, _)| p.starts_with("monorepo/beta/")));
    assert_ne!(start, s.revision("r").unwrap().unwrap());
    write(p, "monorepo/beta/composer.json", "broken JSON");
    assert!(facts(&mut s, p).is_empty());
}
#[cfg(unix)]
#[test]
fn a_manifest_symlink_never_grants_composer_evidence_or_enables_conventional_fallback() {
    use std::os::unix::fs::symlink;
    let t = tempdir().unwrap();
    let p = t.path();
    let app = p.join("repo");
    fixture(&app);
    let mut s = Store::memory().unwrap();
    assert_eq!(facts(&mut s, &app), baseline());
    write(
        p,
        "outside.json",
        r#"{"require":{"laravel/framework":"^12"}}"#,
    );
    symlink(p.join("outside.json"), app.join("composer.json")).unwrap();
    assert!(facts(&mut s, &app).is_empty());
    fs::remove_file(app.join("composer.json")).unwrap();
    assert_eq!(facts(&mut s, &app), baseline());
}

#[test]
fn unconstructible_event_or_abstract_listener_is_not_a_valid_receiver_even_with_registered_types() {
    let t = tempdir().unwrap();
    let p = t.path();
    fixture(p);
    let mut s = Store::memory().unwrap();
    let f = "app/Events/SongLiked.php";
    let concrete = fs::read_to_string(p.join(f)).unwrap();
    assert_eq!(facts(&mut s, p), baseline());
    let no_like: BTreeSet<_> = baseline()
        .into_iter()
        .filter(|(source, _, _)| source != "like")
        .collect();
    for declaration in [
        "interface SongLiked {}",
        "abstract class SongLiked {}",
        "trait SongLiked {}",
        "enum SongLiked {}",
        "class SongLiked { private function __construct(){} }",
    ] {
        write(p, f, &format!("<?php namespace App\\Events; {declaration}"));
        assert_eq!(facts(&mut s, p), no_like, "{declaration}");
    }
    write(p, f, &concrete);
    let receiver = fs::read_to_string(p.join(LOVE)).unwrap();
    write(
        p,
        LOVE,
        &receiver.replace("class LoveTrack", "abstract class LoveTrack"),
    );
    assert_eq!(facts(&mut s, p), no_like);
    write(p, LOVE, &receiver);
    assert_eq!(facts(&mut s, p), baseline());
}
