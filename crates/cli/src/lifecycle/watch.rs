use super::*;
use crate::watch_queue::{Notice, Outcome, Queue};
use crate::watch_scope::{HeldRoot, Hint, Subscription};
use anyhow::bail;
use notify::{
    event::{AccessKind, AccessMode},
    Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher,
};
use std::time::Duration;
use tokio::sync::oneshot;

type Endpoint = (SocketAddr, PathBuf, bool);

/// Wake only on potentially mutating filesystem notifications; reads by the indexer must
/// not trigger a rewrite loop. Kernel overflow/errors cause a full reconciliation.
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
    rt.block_on(serve(db, repo, args, endpoint))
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
            match cg_indexer::sync_paths(w, held.duplicate()?, root, id, &rev, paths) {
                Ok(r) => return Ok((serde_json::to_value(r)?, false)),
                Err(err) if err.is::<cg_indexer::FullScopeRequired>() => (),
                Err(err) => return Err(err),
            }
        }
    }
    let r = cg_indexer::index_held(w, root, held.duplicate()?, id, opts)?;
    Ok((serde_json::to_value(r)?, true))
}

async fn serve(
    db: &Path,
    repo: Option<&str>,
    args: WatchArgs,
    endpoint: Option<Endpoint>,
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
    let server = if let Some((addr, path, dashboard)) = endpoint {
        ensure!(addr.ip().is_loopback(), "plain HTTP requires loopback");
        let token = crate::http::load_token(&path)?;
        let listener = tokio::net::TcpListener::bind(addr).await?;
        Some((listener, token, dashboard))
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
    let queued = queue.clone();
    let watch_root = root.clone();
    let watch_db = db.clone();
    let watch_fd = held.clone();
    let mut watcher = Subscription::default();
    watcher.start(|| {
        let mut backend = RecommendedWatcher::new(
            move |event| {
                observations(event, &watch_root, &watch_db, |p| match p {
                    None => queued.observe(None),
                    Some(path) => match watch_fd.classify(path) {
                        Hint::Ignore => (),
                        Hint::Full => queued.observe(None),
                        Hint::Named => queued.observe(Some(path)),
                    },
                })
            },
            Config::default().with_follow_symlinks(false),
        )?;
        backend.watch(&root, RecursiveMode::Recursive)?;
        Ok(backend)
    })?;
    ensure!(watcher.active(), "watch subscription unavailable");
    let mut signal = tokio::spawn(shutdown());
    let opts = options(&args.index);
    held.verify(&root, identity)?;
    let res = publish(&mut store, &root, &held, identity, &id, &opts, None);
    if res.is_ok() {
        managed.finish(&store)?;
    }
    match res {
        Ok((report, _)) => eprintln!(
            "watch published repo={} revision={}",
            id, report["revision"]
        ),
        Err(err) => {
            if store.revision(&id)?.is_none() {
                return Err(err);
            }
            queue.observe(None);
            eprintln!("initial sync failed; retaining last snapshot: {err:#}");
        }
    }
    owner.verify(|| store.verify_writer_identity())?;
    let (stop, rx) = oneshot::channel::<()>();
    let service = if let Some((listener, token, dashboard)) = server {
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
        let watch = queue.clone();
        Some(tokio::spawn(async move {
            axum::serve(
                listener,
                crate::http::router_pinned(service, token, dashboard, pool, Some(watch)),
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
    loop {
        tokio::select! {
            biased;
            r=&mut signal=>{r??;break;}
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
                let notice=queue.finish_as(fence,outcome,full_scan);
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
    Ok(())
}

#[cfg(test)]
#[path = "watch_events_test.rs"]
mod events_test;
