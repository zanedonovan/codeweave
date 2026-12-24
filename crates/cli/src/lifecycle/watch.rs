use super::*;
use crate::watch_queue::{Notice, Outcome, Queue, SubscriptionAction};
use crate::watch_scope::{HeldRoot, Hint, Subscription};
use anyhow::bail;
use notify::{
    event::{AccessKind, AccessMode},
    Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher,
};
use std::time::Duration;
use tokio::sync::oneshot;

pub(super) struct Endpoint {
    pub(super) addr: SocketAddr,
    pub(super) token_path: PathBuf,
    pub(super) dashboard: bool,
    pub(super) queue_reads: bool,
    pub(super) control_dir: Option<PathBuf>,
}

/// Wake only on potentially mutating filesystem notifications; reads by the indexer must
/// not trigger a rewrite loop. A reported rescan is a full reconciliation hint;
/// the actual subscription callback handles backend errors independently.
fn observations(
    event: notify::Result<Event>,
    root: &Path,
    db: &Path,
    mut add: impl FnMut(Option<&Path>),
) {
    let Ok(e) = event else {
        add(None);
        return;
    };
    if e.need_rescan() {
        add(None);
        return;
    }
    match e.kind {
        EventKind::Access(AccessKind::Close(AccessMode::Write)) => (),
        EventKind::Access(_) => return,
        _ => (),
    }
    if e.paths.is_empty() {
        add(None);
        return;
    }
    let database = db.as_os_str();
    for p in &e.paths {
        if p == root {
            add(None);
            return;
        }
        if p.as_os_str() == database
            || ["-wal", "-shm", "-journal", ".writer.lock"]
                .iter()
                .any(|suffix| {
                    let mut s = database.to_owned();
                    s.push(suffix);
                    p.as_os_str() == s
                })
        {
            continue;
        }
        let Ok(rel) = p.strip_prefix(root) else {
            continue;
        };
        if !rel
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            continue;
        }
        if !rel
            .components()
            .any(|c| crate::watch_scope::ignored_component(c.as_os_str()))
            && (!rel.starts_with(".git")
                || rel == Path::new(".git/HEAD")
                || rel == Path::new(".git/index")
                || rel.starts_with(".git/refs"))
        {
            add(Some(rel));
        }
    }
}
/// Actual native callback seam. A late old callback cannot enqueue anything
/// for a replacement subscription; the observation is checked again under the
/// queue lock after optional held-directory metadata classification.
fn accept_event(
    queue: &Queue,
    epoch: u64,
    held: &HeldRoot,
    root: &Path,
    db: &Path,
    event: notify::Result<Event>,
) {
    let Ok(event) = event else {
        queue.subscription_fault(epoch);
        return;
    };
    if !queue.accepts_subscription(epoch) {
        return;
    }
    observations(Ok(event), root, db, |hint| match hint {
        None => queue.observe_subscription(epoch, None),
        Some(path) => match held.classify(path) {
            Hint::Ignore => (),
            Hint::Full => queue.observe_subscription(epoch, None),
            Hint::Named => queue.observe_subscription(epoch, Some(path)),
        },
    });
}

/// The outer error is an authority/invariant failure, not a transient backend
/// allocation error. Only the latter is eligible for the bounded rearm loop.
enum Registration {
    Live,
    Unavailable(anyhow::Error),
}
fn registration_failed(
    watcher: &mut Subscription<RecommendedWatcher>,
    queue: &Queue,
    epoch: u64,
    err: anyhow::Error,
) -> Result<Registration> {
    queue.subscription_fault(epoch);
    ensure!(
        queue.subscription_retirement_due(epoch),
        "inconsistent watch registration retirement authority"
    );
    watcher.stop();
    ensure!(
        queue.subscription_retired(epoch),
        "inconsistent watch registration retirement"
    );
    Ok(Registration::Unavailable(err))
}
fn register_subscription(
    watcher: &mut Subscription<RecommendedWatcher>,
    root: &Path,
    db: &Path,
    held: &std::sync::Arc<HeldRoot>,
    identity: (u64, u64),
    queue: &std::sync::Arc<Queue>,
    epoch: u64,
) -> Result<Registration> {
    held.verify(root, identity)?;
    ensure!(!watcher.active(), "overlapping native watch registration");
    let queued = queue.clone();
    let watched = root.to_path_buf();
    let archive = db.to_path_buf();
    let watch_fd = held.clone();
    let registered = watcher.start(|| {
        let mut backend = RecommendedWatcher::new(
            move |event| accept_event(&queued, epoch, &watch_fd, &watched, &archive, event),
            Config::default().with_follow_symlinks(false),
        )?;
        backend.watch(root, RecursiveMode::Recursive)?;
        Ok(backend)
    });
    if let Err(err) = registered {
        return registration_failed(watcher, queue, epoch, err);
    }
    if let Err(err) = held.verify(root, identity) {
        watcher.stop();
        return Err(err);
    }
    if !queue.subscription_registered(epoch) {
        // A callback can have already reported an error while the OS
        // subscription was being constructed, even if watch() returned Ok.
        return registration_failed(
            watcher,
            queue,
            epoch,
            anyhow::anyhow!("native watch backend reported failure during registration"),
        );
    }
    ensure!(watcher.active(), "watch subscription unavailable");
    Ok(Registration::Live)
}

struct RecoveryContext<'a> {
    root: &'a Path,
    db: &'a Path,
    held: &'a std::sync::Arc<HeldRoot>,
    identity: (u64, u64),
    queue: &'a std::sync::Arc<Queue>,
}
#[derive(Debug, PartialEq, Eq)]
enum RecoveryNotice {
    Retired,
    Registered,
    Retry,
}
/// One supervisor transition, shared with the native integration test. The
/// writer/checkout authority is supplied by the existing supervising owner;
/// no callback or recovery request can nominate a new path or writer.
fn recover_subscription(
    ctx: &RecoveryContext<'_>,
    watcher: &mut Subscription<RecommendedWatcher>,
    action: SubscriptionAction,
    verify_writer: impl Fn() -> Result<()>,
) -> Result<RecoveryNotice> {
    match action {
        SubscriptionAction::Retire(epoch) => {
            ensure!(
                ctx.queue.subscription_retirement_due(epoch),
                "stale watch subscription retirement"
            );
            watcher.stop();
            ensure!(
                ctx.queue.subscription_retired(epoch),
                "inconsistent watch subscription retirement"
            );
            Ok(RecoveryNotice::Retired)
        }
        SubscriptionAction::Rearm(previous) => {
            verify_writer()?;
            let epoch = ctx
                .queue
                .begin_subscription(Some(previous))
                .context("inconsistent watch retry epoch")?;
            let result = register_subscription(
                watcher,
                ctx.root,
                ctx.db,
                ctx.held,
                ctx.identity,
                ctx.queue,
                epoch,
            )?;
            verify_writer()?;
            Ok(match result {
                Registration::Live => RecoveryNotice::Registered,
                Registration::Unavailable(_) => RecoveryNotice::Retry,
            })
        }
    }
}

#[cfg(test)]
fn changes(event: notify::Result<Event>, root: &Path, db: &Path) -> bool {
    let mut matched = false;
    observations(event, root, db, |_| matched = true);
    matched
}
#[cfg(unix)]
fn directory_identity(root: &Path) -> Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = root.metadata()?;
    Ok((m.dev(), m.ino()))
}
#[cfg(not(unix))]
fn directory_identity(_: &Path) -> Result<(u64, u64)> {
    bail!("verified watcher rooting requires Unix")
}
pub(super) fn supervise(
    db: &Path,
    repo: Option<&str>,
    args: WatchArgs,
    endpoint: Option<Endpoint>,
) -> Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    // Hold owner-control locks outside the async runtime. Even if a service
    // drain times out, Tokio joins its blocking workers before this run's
    // generation can be reported inactive or handed to a replacement.
    let mut control = None;
    let result = rt.block_on(serve(db, repo, args, endpoint, &mut control));
    drop(rt);
    drop(control);
    result
}
async fn shutdown() -> Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut term = signal(SignalKind::terminate())?;
        tokio::select! {r=tokio::signal::ctrl_c()=>r?,_=term.recv()=>()}
    }
    #[cfg(not(unix))]
    {
        tokio::signal::ctrl_c().await?;
    }
    Ok(())
}
/// Only profile rejections before publication may fall back. A storage, identity,
/// source safety or concurrency error is not permission to broaden this attempt.
fn publish(
    w: &mut Store,
    root: &Path,
    held: &HeldRoot,
    identity: (u64, u64),
    id: &str,
    opts: &cg_indexer::IndexOptions,
    paths: Option<&[String]>,
) -> Result<(Value, bool)> {
    held.verify(root, identity)?;
    if let Some(paths) = paths.filter(|_| {
        opts.excludes.is_empty()
            && opts.scip.is_empty()
            && !opts.store_source
            && !opts.no_scip_guard
    }) {
        if let Some(rev) = w.revision(id)? {
            match cg_indexer::sync_watch_paths(w, held.duplicate()?, root, id, &rev, paths) {
                Ok(r) => return Ok((serde_json::to_value(r)?, false)),
                Err(err) if err.is::<cg_indexer::FullScopeRequired>() => (),
                Err(err) => return Err(err),
            }
        }
    }
    held.verify(root, identity)?;
    let r = cg_indexer::index_held(w, root, held.duplicate()?, id, opts)?;
    Ok((serde_json::to_value(r)?, true))
}

async fn serve(
    db: &Path,
    repo: Option<&str>,
    args: WatchArgs,
    endpoint: Option<Endpoint>,
    control: &mut Option<daemon_control::Run>,
) -> Result<()> {
    let root = safe_root(&args.index.path)?;
    if let Some(reason) = crate::watch_policy::for_current_host(&root) {
        bail!("watch disabled: {reason}");
    }
    let identity = directory_identity(&root)?;
    let held = std::sync::Arc::new(HeldRoot::open(&root, args.index.scip.is_empty())?);
    held.verify(&root, identity)?;
    let configured = if repo.is_none() {
        cg_indexer::repo_id_held(held.duplicate()?)?
    } else {
        None
    };
    let selector = repo
        .or(configured.as_deref())
        .context("watch requires --repo <id> or spannercg.json with repoId")?;
    let id = selected_repo(&root, Some(selector))?;
    // Bind/authenticate first, before even initial graph publication on a bad endpoint.
    let server = if let Some(endpoint) = endpoint {
        ensure!(
            endpoint.addr.ip().is_loopback(),
            "plain HTTP requires loopback"
        );
        let local = endpoint
            .control_dir
            .as_deref()
            .map(daemon_control::Directory::open)
            .transpose()?;
        if let Some(directory) = local.as_ref() {
            directory.check_scope(&root, db, &endpoint.token_path)?;
        }
        let token = crate::http::load_token(&endpoint.token_path)?;
        let listener = tokio::net::TcpListener::bind(endpoint.addr).await?;
        // Never create a control record/lock or graph writer when binding fails.
        if let Some(directory) = local {
            *control = Some(daemon_control::Run::acquire(directory)?);
        }
        Some((listener, token, endpoint.dashboard, endpoint.queue_reads))
    } else {
        None
    };
    let (mut store, lease, managed) = writer(db)?;
    let owner = crate::archive_access::Ownership::new(Some((super::lock_name(db)?, lease)));
    owner.verify(|| store.supervise_writer())?;
    let db = db.canonicalize()?;
    let raw = std::env::var("SPANNERCG_WATCH_DEBOUNCE_MS").ok();
    let explicit = args.debounce_ms.is_some()
        || crate::watch_policy::parse_debounce_env(raw.as_deref()).is_some();
    let quiet = Duration::from_millis(crate::watch_policy::effective_debounce(
        args.debounce_ms,
        raw.as_deref(),
    ));
    let periodic = Duration::from_secs(args.reconcile_secs);
    let queue = std::sync::Arc::new(if explicit {
        Queue::with_small_batch_policy(quiet, periodic, false)
    } else {
        Queue::new(quiet, periodic)
    });
    let mut watcher = Subscription::default();
    let initial_epoch = queue
        .begin_subscription(None)
        .context("watch startup epoch unavailable")?;
    match register_subscription(
        &mut watcher,
        &root,
        &db,
        &held,
        identity,
        &queue,
        initial_epoch,
    )? {
        Registration::Live => (),
        Registration::Unavailable(err) => return Err(err.context("watch subscription unavailable")),
    }
    let initial = queue
        .initial_batch(initial_epoch)
        .context("watch subscription failed before initial reconciliation")?;
    let mut signal = tokio::spawn(shutdown());
    let opts = options(&args.index);
    held.verify(&root, identity)?;
    let res = publish(&mut store, &root, &held, identity, &id, &opts, None);
    if res.is_ok() {
        managed.finish(&store)?;
    }
    let outcome = match &res {
        Ok(_) => Outcome::Published,
        Err(err) if cg_core::is_storage_contention(err) => Outcome::Busy,
        Err(_) => Outcome::Failed,
    };
    queue.finish_as(initial.fence, outcome, true);
    match res {
        Ok((report, _)) => eprintln!(
            "watch published repo={} revision={}",
            id, report["revision"]
        ),
        Err(err) => {
            if store.revision(&id)?.is_none() {
                return Err(err);
            }
            eprintln!("initial sync failed; retaining last snapshot: {err:#}");
        }
    }
    owner.verify(|| store.verify_writer_identity())?;
    ensure!(
        queue.live_subscription(initial_epoch),
        "watch subscription failed before service readiness"
    );
    let (stop, rx) = oneshot::channel::<()>();
    let service = if let Some((listener, token, dashboard, queue_reads)) = server {
        let service = crate::rpc::Service {
            db: db.clone(),
            repo: Some(id.clone()),
            root: None,
            catalog: crate::catalog::Catalog::new(None)?,
        };
        eprintln!(
            "read-only MCP endpoint http://{}/mcp",
            listener.local_addr()?
        );
        let pool = crate::archive_access::Pool::for_writer(&store, owner.clone())?;
        ensure!(
            queue.live_subscription(initial_epoch),
            "watch subscription failed before service readiness"
        );
        if let Some(run) = control.as_mut() {
            owner.verify(|| store.verify_writer_identity())?;
            run.publish_ready(&db, &id)?;
            owner.verify(|| store.verify_writer_identity())?;
        }
        let watch = queue.clone();
        Some(tokio::spawn(async move {
            axum::serve(
                listener,
                crate::http::router_pinned(
                    service,
                    token,
                    dashboard,
                    pool,
                    Some(watch),
                    queue_reads,
                ),
            )
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await
        }))
    } else {
        None
    };
    eprintln!("watch ready");
    let root = std::sync::Arc::new(root);
    let opts = std::sync::Arc::new(opts);
    let store = std::sync::Arc::new(std::sync::Mutex::new(store));
    let mut control_tick = tokio::time::interval(Duration::from_millis(150));
    control_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut control_fault = None;
    let mut watch_fault = None;
    loop {
        tokio::select! {
            biased;
            r=&mut signal=>{r??;break;}
            _=control_tick.tick(), if control.is_some()=>{
                // Poll only the exact current local run. A failed control
                // identity revokes this opt-in supervisor's own authority.
                match control.as_ref().unwrap().stop_requested() {
                    Ok(true)=>break,
                    Ok(false)=>(),
                    Err(err)=>{control_fault=Some(err);break;}
                }
            }
            action=queue.next_subscription_action()=>{
                let context=RecoveryContext{root:&root,db:&db,held:&held,identity,queue:&queue};
                let verify = || owner.verify(|| {
                    store.lock().map_err(|_|anyhow::anyhow!("writer unavailable"))?.verify_writer_identity()
                });
                match recover_subscription(&context,&mut watcher,action,verify) {
                    Ok(RecoveryNotice::Retired)=>eprintln!("watch notification backend lost; periodic full reconciliation and bounded retry remain active"),
                    Ok(RecoveryNotice::Registered)=>(),
                    Ok(RecoveryNotice::Retry)=>eprintln!("watch subscription retry failed; periodic full reconciliation remains active"),
                    Err(err)=>{watch_fault=Some(err);break;}
                }
            }
            batch=queue.next_batch()=>{
                let owner=owner.clone();let store=store.clone();let root=root.clone();let id=id.clone();let opts=opts.clone();
                let fence=batch.fence;let held=held.clone();
                let result=tokio::task::spawn_blocking(move||->Result<(Value,bool)>{
                    let mut w=store.lock().map_err(|_|anyhow::anyhow!("writer unavailable"))?;
                    owner.verify(||w.verify_writer_identity())?;
                    let res=publish(&mut w,&root,&held,identity,&id,&opts,batch.paths.as_deref());
                    owner.verify(||w.verify_writer_identity())?;
                    res
                }).await?;
                let outcome=match &result{
                    Ok(_)=>Outcome::Published,
                    Err(err) if cg_core::is_storage_contention(err)=>Outcome::Busy,
                    Err(_)=>Outcome::Failed,
                };
                let was_degraded=queue.degraded();
                let was_first=queue.healthy();
                let full_scan=result.as_ref().is_ok_and(|(_,full)|*full);
                let was_reconciled=queue.subscription_reconciled();
                let notice=queue.finish_as(fence,outcome,full_scan);
                if !was_reconciled && queue.subscription_reconciled(){eprintln!("watch subscription reconciled");}
                if !was_degraded && queue.degraded(){ eprintln!("watch degraded; full repair pending; retries remain bounded"); }
                else if was_degraded && !queue.degraded(){eprintln!("watch recovered");}
                match (notice,result) {
                    (Notice::Complete,Ok((report,full))) if report["published"]==true => eprintln!("watch published repo={} revision={} mode={}",report["repo"],report["revision"],if full {"full"} else {"scoped"}),
                    (Notice::SuppressBusy,_) if was_first =>eprintln!("watch busy; previous revision retained; retry scheduled"),
                    (Notice::Error,Err(err))=>{
                        let observations=queue.named_backlog().map(|(n,age)|format!("{n} observed path(s), oldest {age} ms"))
                            .unwrap_or_else(||"full rescan pending".into());
                        eprintln!("sync failed; prior snapshot retained on index failure ({observations}): {err:#}");
                    },
                    _=>(),
                }
            }
        }
    }
    if let Some(run) = control.as_mut() {
        if let Err(e) = run.mark_draining() {
            if control_fault.is_none() {
                control_fault = Some(e);
            }
        }
    }
    watcher.stop();
    let _ = stop.send(());
    if let Some(mut svc) = service {
        match tokio::time::timeout(Duration::from_secs(5), &mut svc).await {
            Ok(result) => result??,
            Err(_) => {
                svc.abort();
                let _ = svc.await;
            }
        }
    }
    eprintln!("watch stopped");
    if let Some(err) = control_fault {
        return Err(err.context("owner control authority lost; supervisor stopped"));
    }
    if let Some(err) = watch_fault {
        return Err(err.context("watch subscription authority lost; supervisor stopped"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "watch_events_test.rs"]
mod events_test;

#[cfg(all(test, unix))]
#[path = "watch_resource_test.rs"]
mod resource_test;
