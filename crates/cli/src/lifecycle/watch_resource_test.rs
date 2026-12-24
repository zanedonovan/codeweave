//! Native resource/rearm controls. Errors explicitly injected at accept_event
//! are not OS-generated; all registrations, source publication and filesystem
//! mutation observations use the actual native backend and SQLite store.
use super::*;
use serde_json::json;
use std::{fs, sync::Arc};

#[cfg(target_os = "linux")]
#[test]
fn actual_backend_descriptor_limit_and_recovery() -> Result<()> {
    const CHILD: &str = "CODEWEAVE_TEST_LOCAL_WATCH_DESCRIPTOR_CHILD";
    const MARKER: &str = "actual_linux_emfile_and_registration_recovery";
    if std::env::var_os(CHILD).is_none() {
        // The soft limit is private to the disposable test child. Never change
        // the running suite's limits or exhaust a shared inotify quota.
        let out = std::process::Command::new(std::env::current_exe()?)
            .args([
                "lifecycle::watch::resource_test::actual_backend_descriptor_limit_and_recovery",
                "--exact",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD, "1")
            .output()?;
        ensure!(
            out.status.success(),
            "isolated watcher resource fixture failed: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        ensure!(
            String::from_utf8_lossy(&out.stdout).contains(MARKER),
            "isolated child did not prove actual resource error and recovery"
        );
        return Ok(());
    }
    let t = tempfile::tempdir()?;
    let root = t.path().canonicalize()?;
    let marker = root.join("entry.ts");
    fs::write(&marker, "export function oldSymbol(){return 1}\n")?;
    fn set_limit(limit: &libc::rlimit) -> Result<()> {
        // SAFETY: the initialized limit is passed read-only to setrlimit on
        // this process. Its hard limit is not changed.
        if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, limit) } != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(())
    }
    struct Restore(libc::rlimit);
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = set_limit(&self.0);
        }
    }
    let mut limit = std::mem::MaybeUninit::<libc::rlimit>::uninit();
    // SAFETY: getrlimit initializes the structure on success. Never read it
    // if the syscall failed.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, limit.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    // SAFETY: initialized by successful getrlimit above.
    let original = unsafe { limit.assume_init() };
    let smaller = libc::rlimit {
        rlim_cur: original.rlim_cur.min(64),
        rlim_max: original.rlim_max,
    };
    let guard = Restore(original);
    set_limit(&smaller)?;
    let mut fds = Vec::new();
    let mut exhausted = false;
    for _ in 0..=64 {
        match File::open(&marker) {
            Ok(f) => fds.push(f),
            Err(e) => {
                assert_eq!(e.raw_os_error(), Some(libc::EMFILE));
                exhausted = true;
                break;
            }
        }
    }
    assert!(
        exhausted,
        "did not reach this child's actual descriptor limit"
    );
    let actual = RecommendedWatcher::new(
        |_: notify::Result<Event>| {},
        Config::default().with_follow_symlinks(false),
    );
    let Err(err) = actual else {
        bail!("native watcher creation did not refuse actual EMFILE")
    };
    assert!(
        matches!(&err.kind,notify::ErrorKind::Io(e) if e.raw_os_error()==Some(libc::EMFILE)),
        "unexpected watcher resource error: {err}"
    );
    drop(fds);
    set_limit(&guard.0)?;
    let (tx, rx) = std::sync::mpsc::channel();
    let mut actual = RecommendedWatcher::new(
        move |event: notify::Result<Event>| {
            let _ = tx.send(event);
        },
        Config::default().with_follow_symlinks(false),
    )?;
    actual.watch(&root, RecursiveMode::Recursive)?;
    fs::write(&marker, "export function recoveredSymbol(){return 2}\n")?;
    let end = std::time::Instant::now() + Duration::from_secs(5);
    let mut observed = false;
    while let Ok(event) = rx.recv_timeout(end.saturating_duration_since(std::time::Instant::now()))
    {
        let e = event?;
        if e.paths.contains(&marker) && !matches!(e.kind, EventKind::Access(AccessKind::Read)) {
            observed = true;
            break;
        }
        if std::time::Instant::now() >= end {
            break;
        }
    }
    assert!(
        observed,
        "restored actual subscription did not observe a real file mutation"
    );
    drop(actual);
    println!("{MARKER}");
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn real_watch_fault_poll_rearm_and_fenced_publication_preserve_old_readers() -> Result<()> {
    use tokio::time::timeout;
    let t = tempfile::tempdir()?;
    let root = t.path().join("checkout");
    let peer = t.path().join("peer");
    fs::create_dir(&root)?;
    fs::create_dir(&peer)?;
    let root = root.canonicalize()?;
    let peer = peer.canonicalize()?;
    let entry = root.join("entry.ts");
    fs::write(&entry, "export function firstSymbol(){return 1}\n")?;
    fs::write(
        peer.join("peer.ts"),
        "export function peerSymbol(){return 1}\n",
    )?;
    let db = t.path().join("graph.sqlite");
    let mut writer = Store::open(&db)?;
    writer.supervise_writer()?;
    let opts = Default::default();
    let identity = directory_identity(&root)?;
    let peer_held = HeldRoot::open(&peer, true)?;
    publish(
        &mut writer,
        &peer,
        &peer_held,
        directory_identity(&peer)?,
        "peer",
        &opts,
        None,
    )?;
    let peer_revision = writer.revision("peer")?.unwrap();
    let held = Arc::new(HeldRoot::open(&root, true)?);
    let queue = Arc::new(Queue::new(
        Duration::from_millis(25),
        Duration::from_secs(3600),
    ));
    let mut watcher = Subscription::default();
    let recovery = RecoveryContext {
        root: &root,
        db: &db,
        held: &held,
        identity,
        queue: &queue,
    };
    let first = queue.begin_subscription(None).unwrap();
    assert!(matches!(
        register_subscription(&mut watcher, &root, &db, &held, identity, &queue, first)?,
        Registration::Live
    ));
    let initial = queue.initial_batch(first).unwrap();
    let (_, full) = publish(&mut writer, &root, &held, identity, "r", &opts, None)?;
    queue.finish_as(initial.fence, Outcome::Published, full);
    assert!(queue.subscription_reconciled());
    let revision = writer.revision("r")?.unwrap();
    let reader = Store::open_read_only(&db)?;
    let pinned = reader.read_view()?;
    assert_eq!(pinned.snapshot_revision("r")?, revision);
    let has = |store: &Store, symbol: &str| -> Result<bool> {
        let q = store.query(Some("r"), "search", &json!({"query":symbol}))?;
        Ok(q["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["name"] == symbol))
    };
    let old = pinned.query(Some("r"), "search", &json!({"query":"firstSymbol"}))?;
    assert!(old["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["name"] == "firstSymbol"));
    // An overflow/rescan flag on an otherwise current backend is not itself
    // a reported backend error.
    accept_event(
        &queue,
        first,
        &held,
        &root,
        &db,
        Ok(Event::new(EventKind::Other).set_flag(notify::event::Flag::Rescan)),
    );
    assert!(queue.subscription_reconciled());
    assert_eq!(queue.read_receipt()["fullReconcilePending"], true);
    // Explicit injection at the real native typed callback seam. The actual
    // backend was registered above; no claim that the OS emitted this error.
    accept_event(
        &queue,
        first,
        &held,
        &root,
        &db,
        Err(notify::Error::generic("injected private checkout path")),
    );
    assert_eq!(queue.read_receipt()["subscriptionState"], "recovering");
    assert!(!queue
        .read_receipt()
        .to_string()
        .contains("private checkout"));
    let action = queue.next_subscription_action().await;
    assert_eq!(action, SubscriptionAction::Retire(first));
    assert_eq!(
        recover_subscription(&recovery, &mut watcher, action, || writer
            .verify_writer_identity())?,
        RecoveryNotice::Retired
    );
    assert!(!watcher.active());
    fs::write(&entry, "export function broken( {\n")?;
    let broken = timeout(Duration::from_secs(2), queue.next_batch()).await?;
    assert!(broken.paths.is_none());
    assert!(publish(
        &mut writer,
        &root,
        &held,
        identity,
        "r",
        &opts,
        broken.paths.as_deref()
    )
    .is_err());
    queue.finish_as(broken.fence, Outcome::Failed, false);
    assert_eq!(pinned.snapshot_revision("r")?, revision);
    let fresh = Store::open_read_only(&db)?;
    assert_eq!(fresh.revision("r")?.as_deref(), Some(revision.as_str()));
    assert!(has(&fresh, "firstSymbol")?);
    assert!(!queue.subscription_reconciled());
    // The backend is physically retired; this real checkout change is recovered
    // by the latched full repair, not a made-up new notification.
    fs::write(&entry, "export function pollingSymbol(){return 2}\n")?;
    let repair = timeout(Duration::from_secs(2), queue.next_batch()).await?;
    assert!(repair.paths.is_none());
    let (_, full) = publish(
        &mut writer,
        &root,
        &held,
        identity,
        "r",
        &opts,
        repair.paths.as_deref(),
    )?;
    queue.finish_as(repair.fence, Outcome::Published, full);
    assert_eq!(queue.read_receipt()["subscriptionState"], "polling");
    assert_eq!(queue.read_receipt()["degraded"], false);
    assert_eq!(pinned.snapshot_revision("r")?, revision);
    assert!(has(&Store::open_read_only(&db)?, "pollingSymbol")?);
    assert_eq!(
        writer.revision("peer")?.as_deref(),
        Some(peer_revision.as_str())
    );

    let action = timeout(Duration::from_secs(3), queue.next_subscription_action()).await?;
    assert_eq!(action, SubscriptionAction::Rearm(first));
    // Actual replacement crosses the exact supervisor transition, including
    // both actual archive-identity checks and the held-root registration.
    assert_eq!(
        recover_subscription(&recovery, &mut watcher, action, || writer
            .verify_writer_identity())?,
        RecoveryNotice::Registered
    );
    let next = first.checked_add(1).unwrap();
    assert!(queue.live_subscription(next));
    assert!(watcher.active());
    // Even an erroneously replayed obsolete action is rejected before Drop.
    let stale = recover_subscription(
        &recovery,
        &mut watcher,
        SubscriptionAction::Retire(first),
        || writer.verify_writer_identity(),
    );
    assert!(stale.is_err() && watcher.active() && queue.live_subscription(next));
    accept_event(
        &queue,
        first,
        &held,
        &root,
        &db,
        Err(notify::Error::generic("late old epoch")),
    );
    assert_eq!(queue.read_receipt()["subscriptionState"], "reconciling");
    let new_full = timeout(Duration::from_secs(2), queue.next_batch()).await?;
    assert!(new_full.paths.is_none());
    let (_, full) = publish(
        &mut writer,
        &root,
        &held,
        identity,
        "r",
        &opts,
        new_full.paths.as_deref(),
    )?;
    queue.finish_as(new_full.fence, Outcome::Published, full);
    assert!(queue.subscription_reconciled());
    // Real kernel event after successful re-arm, no synthetic event for this edit.
    fs::write(&entry, "export function rearmedSymbol(){return 3}\n")?;
    timeout(Duration::from_secs(8), async {
        loop {
            let batch = queue.next_batch().await;
            let (_, full) = publish(
                &mut writer,
                &root,
                &held,
                identity,
                "r",
                &opts,
                batch.paths.as_deref(),
            )?;
            queue.finish_as(batch.fence, Outcome::Published, full);
            if has(&Store::open_read_only(&db)?, "rearmedSymbol")? {
                break;
            }
        }
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    assert!(queue.subscription_reconciled());
    assert_eq!(pinned.snapshot_revision("r")?, revision);
    assert_eq!(
        writer.revision("peer")?.as_deref(),
        Some(peer_revision.as_str())
    );
    let fixed = writer.revision("r")?.unwrap();

    // After an actual retire, a changed visible checkout cannot become the
    // replacement subscription's implicit root authority.
    accept_event(
        &queue,
        next,
        &held,
        &root,
        &db,
        Err(notify::Error::generic("another injected fault")),
    );
    let action = queue.next_subscription_action().await;
    assert_eq!(action, SubscriptionAction::Retire(next));
    assert_eq!(
        recover_subscription(&recovery, &mut watcher, action, || writer
            .verify_writer_identity())?,
        RecoveryNotice::Retired
    );
    fs::rename(&root, t.path().join("former"))?;
    fs::create_dir(&root)?;
    fs::write(
        root.join("replacement.ts"),
        "export function unauthorized(){return 9}\n",
    )?;
    let action = timeout(Duration::from_secs(3), queue.next_subscription_action()).await?;
    assert_eq!(action, SubscriptionAction::Rearm(next));
    let denied = recover_subscription(&recovery, &mut watcher, action, || {
        writer.verify_writer_identity()
    });
    assert!(denied
        .unwrap_err()
        .to_string()
        .contains("directory identity changed"));
    assert!(!watcher.active());
    assert_eq!(writer.revision("r")?.as_deref(), Some(fixed.as_str()));
    assert!(!has(&Store::open_read_only(&db)?, "unauthorized")?);
    watcher.stop();
    Ok(())
}
