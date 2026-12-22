use super::*;
use anyhow::bail;
use notify::{
    event::{AccessKind, AccessMode},
    Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher,
};
use std::time::Duration;
use tokio::{
    sync::{mpsc, oneshot},
    time::Instant,
};

type Endpoint = (SocketAddr, PathBuf, bool);

/// Wake only on potentially mutating filesystem notifications; reads by the indexer must
/// not trigger a rewrite loop. Kernel overflow/errors cause a full reconciliation.
fn changes(event: notify::Result<Event>, root: &Path, db: &Path) -> bool {
    let Ok(e) = event else { return true };
    if e.need_rescan() {
        return true;
    }
    match e.kind {
        EventKind::Access(AccessKind::Close(AccessMode::Write)) => (),
        EventKind::Access(_) => return false,
        _ => (),
    }
    let database = db.as_os_str();
    e.paths.is_empty()
        || e.paths.iter().any(|p| {
            if p == root {
                return true;
            }
            if p.as_os_str() == database
                || ["-wal", "-shm", "-journal", ".writer.lock"]
                    .iter()
                    .any(|ext| {
                        let mut s = database.to_owned();
                        s.push(ext);
                        p.as_os_str() == s
                    })
            {
                return false;
            }
            let Ok(rel) = p.strip_prefix(root) else {
                return false;
            };
            !rel.components().any(|c| {
                matches!(
                    c.as_os_str().to_str(),
                    Some("target" | "node_modules" | ".spannercg")
                )
            }) && (!rel.starts_with(".git")
                || rel == Path::new(".git/HEAD")
                || rel == Path::new(".git/index")
                || rel.starts_with(".git/refs"))
        })
}
#[cfg(unix)]
fn directory_identity(root: &Path) -> Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = root.metadata()?;
    Ok((m.dev(), m.ino()))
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
    let id = selected_repo(&root, repo)?;
    #[cfg(unix)]
    let identity = directory_identity(&root)?;
    // Bind/authenticate first, before even initial graph publication on a bad endpoint.
    let server = if let Some((addr, path, dashboard)) = endpoint {
        ensure!(addr.ip().is_loopback(), "plain HTTP requires loopback");
        let token = crate::http::load_token(&path)?;
        let listener = tokio::net::TcpListener::bind(addr).await?;
        Some((listener, token, dashboard))
    } else {
        None
    };
    let (mut store, lease) = writer(db)?;
    let owner = crate::archive_access::Ownership::new(Some((super::lock_name(db)?, lease)));
    owner.verify(|| store.supervise_writer())?;
    let db = db.canonicalize()?;
    let (wake, mut events) = mpsc::channel::<()>(1);
    let watch_root = root.clone();
    let watch_db = db.clone();
    let mut watcher = RecommendedWatcher::new(
        move |event| {
            if changes(event, &watch_root, &watch_db) {
                let _ = wake.try_send(());
            }
        },
        Config::default().with_follow_symlinks(false),
    )?;
    watcher.watch(&root, RecursiveMode::Recursive)?;
    let mut signal = tokio::spawn(shutdown());
    let opts = options(&args.index);
    let res = index_report(&mut store, &root, &id, &opts);
    match res {
        Ok(report) => eprintln!(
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
        Some(tokio::spawn(async move {
            axum::serve(
                listener,
                crate::http::router_pinned(service, token, dashboard, pool),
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
    let interval = Duration::from_secs(args.reconcile_secs);
    let quiet = Duration::from_millis(args.debounce_ms);
    let mut next = Instant::now() + interval;
    let mut due = None::<Instant>;
    let root = std::sync::Arc::new(root);
    let opts = std::sync::Arc::new(opts);
    let store = std::sync::Arc::new(std::sync::Mutex::new(store));
    loop {
        let deadline = due.unwrap_or(next).min(next);
        tokio::select! {
            biased;
            r=&mut signal=>{r??;break;}
            _=tokio::time::sleep_until(deadline)=>{
                due=None;
                let owner=owner.clone();let store=store.clone();let root=root.clone();let id=id.clone();let opts=opts.clone();
                let result=tokio::task::spawn_blocking(move||->Result<Value>{
                    ensure!(root.canonicalize()?==*root,"checkout was replaced by a symlink");
                    #[cfg(unix)] ensure!(directory_identity(&root)?==identity,"checkout directory identity changed; restart after verifying the new checkout");
                    let mut w=store.lock().map_err(|_|anyhow::anyhow!("writer unavailable"))?;
                    owner.verify(||w.verify_writer_identity())?;
                    let res=index_report(&mut w,&root,&id,&opts);
                    owner.verify(||w.verify_writer_identity())?;
                    res
                }).await?;
                match result{Ok(report)=>{if report["published"]==true{eprintln!("watch published repo={} revision={}",report["repo"],report["revision"]);}},Err(err)=>eprintln!("sync failed; prior snapshot retained on index failure: {err:#}")}
                next=Instant::now()+interval;
            }
            e=events.recv()=>{if e.is_none(){bail!("filesystem event channel closed")}due=Some(Instant::now()+quiet);}
        }
    }
    drop(watcher);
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
