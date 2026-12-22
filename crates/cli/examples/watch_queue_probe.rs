//! Non-shipping async input/callback transport for the unmodified production scheduler.
use anyhow::{bail, ensure, Context, Result};
use codeweave_cli::verification_watch_queue::{
    Batch, HeldRoot, Hint, Notice, Outcome, Queue, Subscription,
};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    ensure!(args.next().as_deref() == Some("watch"), "invalid probe");
    let quiet: u64 = args.next().context("missing debounce")?.parse()?;
    ensure!((25..=30_000).contains(&quiet), "invalid debounce");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_time()
        .build()?;
    let q = Arc::new(Queue::new(
        Duration::from_millis(quiet),
        Duration::from_secs(3600),
    ));
    let (begin, mut begins) = mpsc::channel::<Batch>(1);
    let (end, mut ends) = mpsc::channel::<()>(1);
    let worker = q.clone();
    let task = runtime.spawn(async move {
        loop {
            let fence = worker.next_batch().await;
            if begin.send(fence).await.is_err() || ends.recv().await.is_none() {
                break;
            }
        }
    });
    let mut pending: Option<Batch> = None;
    let mut subscription: Subscription<HeldRoot> = Subscription::default();
    println!("true");
    std::io::stdout().flush()?;
    for l in std::io::stdin().lock().lines() {
        let line = l?;
        if line == "close" {
            break;
        }
        ensure!(line.len() < 10_240, "oversized request");
        let req: Value = serde_json::from_str(&line)?;
        let answer = match req["op"].as_str() {
            Some("start") => {
                let root = req["root"].as_str().context("missing explicit temp root")?;
                json!(subscription.start(|| HeldRoot::open(Path::new(root), true))?)
            }
            Some("stop") => {
                subscription.stop();
                json!(true)
            }
            Some("active") => json!(subscription.active()),
            Some("degraded") => json!(q.degraded()),
            Some("event") => {
                let p = req["path"].as_str().context("missing path")?;
                ensure!(
                    Path::new(p)
                        .components()
                        .all(|c| matches!(c, std::path::Component::Normal(_))),
                    "not root relative"
                );
                let path = Path::new(p);
                match subscription.get().map(|root| root.classify(path)) {
                    Some(Hint::Ignore) => (),
                    Some(Hint::Full) => q.observe(None),
                    Some(Hint::Named) | None => q.observe(Some(path)),
                }
                json!(true)
            }
            Some("gap") => {
                q.observe(None);
                json!(true)
            }
            Some("pending") => {
                let (full, files) = q.observations();
                json!({"full":full,"files":files})
            }
            Some("poll") => {
                if pending.is_none() {
                    if let Ok(fence) = begins.try_recv() {
                        pending = Some(fence);
                        json!(true)
                    } else {
                        json!(false)
                    }
                } else {
                    json!(false)
                }
            }
            Some("batch") => json!(pending.as_ref().context("no batch")?.paths),
            Some("finish") => {
                let fence = pending.take().context("no outstanding callback")?;
                let outcome = match req["outcome"].as_str() {
                    Some("ok") => Outcome::Published,
                    Some("busy") => Outcome::Busy,
                    Some("failed") => Outcome::Failed,
                    _ => bail!("unknown supplied callback outcome"),
                };
                let disposition = q.finish_as(fence.fence, outcome, fence.paths.is_none());
                end.blocking_send(())?;
                json!(match disposition {
                    Notice::Complete => "complete",
                    Notice::SuppressBusy => "quiet",
                    Notice::Error => "error",
                })
            }
            _ => bail!("unknown probe operation"),
        };
        println!("{answer}");
        std::io::stdout().flush()?;
    }
    task.abort();
    Ok(())
}
