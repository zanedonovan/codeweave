//! Process-local scheduling hints for atomic source publication. Empty is not proof of freshness.
use std::{
    collections::BTreeMap,
    path::{Component, Path},
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{sync::Notify, time::Instant};

const MAX_PATHS: usize = 256;
const MAX_PATH_BYTES: usize = 1024;
const MAX_PROMPT_RETRIES: u8 = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Published,
    Busy,
    Failed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Notice {
    Complete,
    SuppressBusy,
    Error,
}

#[derive(Debug)]
struct Entry {
    generation: u64,
    first_seen: u64,
    last_seen: u64,
}

struct State {
    generation: u64,
    paths: BTreeMap<String, Entry>,
    full: Option<u64>,
    in_flight: Option<u64>,
    due: Option<Instant>,
    periodic: Instant,
    retry: Option<Instant>,
    failures: u8,
}

/// Names, if present, were copied under the same lock as the generation fence.
pub struct Batch {
    pub fence: u64,
    pub paths: Option<Vec<String>>,
}
pub struct Queue {
    state: Mutex<State>,
    changed: Notify,
    quiet: Duration,
    interval: Duration,
    fast_small_default: bool,
}
impl Queue {
    pub fn new(quiet: Duration, interval: Duration) -> Self {
        Self::with_small_batch_policy(quiet, interval, true)
    }
    /// Only the implicit default may use the small-batch latency shortcut.
    pub fn with_small_batch_policy(
        quiet: Duration,
        interval: Duration,
        fast_small_default: bool,
    ) -> Self {
        Self {
            state: Mutex::new(State {
                generation: 0,
                paths: BTreeMap::new(),
                full: None,
                in_flight: None,
                due: None,
                periodic: Instant::now() + interval,
                retry: None,
                failures: 0,
            }),
            changed: Notify::new(),
            quiet,
            interval,
            fast_small_default,
        }
    }
    /// Receives only a root-relative notification; unknown path or overflow means rescan.
    /// The kernel callback can write observations even while an earlier scan is executing.
    pub fn observe(&self, path: Option<&Path>) {
        let path = path.and_then(|p| {
            let text = p.to_str()?;
            (!text.is_empty()
                && text.len() <= MAX_PATH_BYTES
                && p.components().all(|c| matches!(c, Component::Normal(_))))
            .then_some(text)
        });
        let mut s = self.state.lock().expect("watch scheduler poisoned");
        // Even a billion events a second cannot reach u64::MAX in a process lifetime.
        s.generation = s
            .generation
            .checked_add(1)
            .expect("watch generation exhausted");
        let g = s.generation;
        if let Some(key) = path
            .filter(|k| s.full.is_none() && (s.paths.len() < MAX_PATHS || s.paths.contains_key(*k)))
        {
            let millis = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64;
            let e = s.paths.entry(key.to_owned()).or_insert(Entry {
                generation: g,
                first_seen: millis,
                last_seen: millis,
            });
            e.generation = g;
            e.last_seen = e.last_seen.max(millis);
        } else {
            s.paths.clear();
            s.full = Some(g);
        }
        let delay = if self.fast_small_default && s.full.is_none() && s.paths.len() <= 2 {
            self.quiet.min(Duration::from_millis(300))
        } else {
            self.quiet
        };
        s.due = Some(Instant::now() + delay);
        drop(s);
        self.changed.notify_one();
    }
    #[cfg(any(test, feature = "verification-probes"))]
    pub async fn next(&self) -> u64 {
        self.next_batch().await.fence
    }
    pub(crate) fn healthy(&self) -> bool {
        self.state
            .lock()
            .expect("watch scheduler poisoned")
            .failures
            == 0
    }
    pub fn degraded(&self) -> bool {
        self.state
            .lock()
            .expect("watch scheduler poisoned")
            .failures
            > MAX_PROMPT_RETRIES
    }
    pub async fn next_batch(&self) -> Batch {
        // Exactly one consumer. A stored Notify permit closes the inspect/await race.
        loop {
            let deadline = {
                let mut s = self.state.lock().expect("watch scheduler poisoned");
                assert!(s.in_flight.is_none(), "overlapping watcher publications");
                let when = s
                    .retry
                    .unwrap_or_else(|| s.due.unwrap_or(s.periodic).min(s.periodic));
                if when <= Instant::now() {
                    let fence = s.generation;
                    s.in_flight = Some(fence);
                    s.due = None;
                    let paths =
                        (s.full.is_none() && !s.paths.is_empty() && s.periodic > Instant::now())
                            .then(|| s.paths.keys().cloned().collect());
                    return Batch { fence, paths };
                }
                when
            };
            tokio::select! { _=self.changed.notified()=>(), _=tokio::time::sleep_until(deadline)=>() }
        }
    }
    #[cfg(any(test, feature = "verification-probes"))]
    pub fn finish(&self, fence: u64, outcome: Outcome) -> Notice {
        self.finish_as(fence, outcome, true)
    }
    pub fn finish_as(&self, fence: u64, outcome: Outcome, full_scan: bool) -> Notice {
        let mut s = self.state.lock().expect("watch scheduler poisoned");
        assert_eq!(s.in_flight.take(), Some(fence));
        let now = Instant::now();
        if full_scan && outcome == Outcome::Published {
            s.periodic = now + self.interval;
        }
        if outcome == Outcome::Published {
            s.paths.retain(|_, entry| entry.generation > fence);
            if s.full.is_some_and(|g| g <= fence) {
                s.full = None;
            }
            s.failures = 0;
            s.retry = None;
        } else {
            s.failures = s.failures.saturating_add(1);
            // Do not let a notification burst or a field query bypass the retry deadline.
            // After a bounded number of prompt retries, fall back to the configured interval.
            let delay = if s.failures <= MAX_PROMPT_RETRIES {
                (self.quiet * (1u32 << (s.failures - 1)))
                    .min(Duration::from_secs(30))
                    .min(self.interval)
            } else {
                // Keep one full repair intent rather than forgetting failed work or
                // waiting hours. The cap bounds wake frequency in the degraded state.
                s.paths.clear();
                s.full = Some(s.generation);
                self.interval.min(Duration::from_secs(30))
            };
            s.retry = Some(now + delay);
        }
        match outcome {
            Outcome::Published => Notice::Complete,
            Outcome::Busy => Notice::SuppressBusy,
            Outcome::Failed => Notice::Error,
        }
    }

    /// Counts only native observations. A zero lower bound does not establish source freshness.
    pub(crate) fn read_receipt(&self) -> serde_json::Value {
        let s = self.state.lock().expect("watch scheduler poisoned");
        serde_json::json!({
            "namedPending": s.full.is_none().then_some(s.paths.len()),
            "fullReconcilePending": s.full.is_some(),
            "publicationRunning": s.in_flight.is_some(),
            "retryPending": s.retry.is_some(),
            "degraded": s.failures > MAX_PROMPT_RETRIES,
            "observationIsNotFreshnessProof": true,
            "sample": "afterIndexedRead",
        })
    }

    pub(crate) fn named_backlog(&self) -> Option<(usize, u64)> {
        let s = self.state.lock().expect("watch scheduler poisoned");
        if s.full.is_some() {
            return None;
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        Some((
            s.paths.len(),
            s.paths
                .values()
                .map(|e| now.saturating_sub(e.first_seen))
                .max()
                .unwrap_or_default(),
        ))
    }

    /// Probe-only serialization of locally observed hints, never an MCP or persisted surface.
    #[cfg(any(test, feature = "verification-probes"))]
    pub fn observations(&self) -> (bool, Vec<serde_json::Value>) {
        let s = self.state.lock().expect("watch scheduler poisoned");
        (
            s.full.is_some(),
            s.paths
                .iter()
                .map(|(p, e)| {
                    serde_json::json!({
                        "path":p,"firstSeenMs":e.first_seen, "lastSeenMs":e.last_seen,
                        "indexing":s.in_flight.is_some_and(|g|e.generation<=g)
                    })
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::time::timeout;
    const SECOND: Duration = Duration::from_secs(1);
    #[tokio::test]
    async fn another_edit_to_the_same_path_survives_the_previous_publication_fence() {
        let q = Queue::new(Duration::from_millis(10), SECOND * 30);
        q.observe(Some(Path::new("x.rs")));
        let first = timeout(SECOND, q.next()).await.unwrap();
        assert_eq!(q.observations().1[0]["indexing"], true);
        q.observe(Some(Path::new("x.rs")));
        assert_eq!(q.observations().1[0]["indexing"], false);
        q.finish(first, Outcome::Published);
        assert_eq!(q.observations().1.len(), 1);
        let second = timeout(SECOND, q.next()).await.unwrap();
        assert!(second > first);
        q.finish(second, Outcome::Published);
        assert!(q.observations().1.is_empty());
    }
    #[tokio::test]
    async fn overflow_and_a_new_full_invalidation_during_batch_are_not_erased_by_success() {
        let q = Queue::new(Duration::from_millis(5), SECOND * 30);
        for n in 0..MAX_PATHS {
            q.observe(Some(Path::new(&format!("{n}.rs"))));
        }
        assert_eq!(q.observations().1.len(), MAX_PATHS);
        q.observe(Some(Path::new("extra.rs")));
        assert_eq!(q.observations(), (true, vec![]));
        let fence = timeout(SECOND, q.next()).await.unwrap();
        q.observe(None);
        q.finish(fence, Outcome::Published);
        assert_eq!(q.observations(), (true, vec![]));
        let next = timeout(SECOND, q.next()).await.unwrap();
        q.finish(next, Outcome::Published);
        assert_eq!(q.observations(), (false, vec![]));
    }
    #[tokio::test]
    async fn new_events_do_not_spin_busy_retries_and_success_resets_the_backoff() {
        let q = Queue::new(Duration::from_millis(100), SECOND * 30);
        q.observe(Some(Path::new("config.json")));
        let fence = timeout(SECOND, q.next()).await.unwrap();
        assert_eq!(q.finish(fence, Outcome::Busy), Notice::SuppressBusy);
        q.observe(Some(Path::new("new.rs")));
        assert!(timeout(Duration::from_millis(12), q.next()).await.is_err());
        let next = timeout(SECOND, q.next()).await.unwrap();
        assert_eq!(q.finish(next, Outcome::Failed), Notice::Error);
        assert!(timeout(Duration::from_millis(70), q.next()).await.is_err());
        let last = timeout(SECOND, q.next()).await.unwrap();
        assert_eq!(q.finish(last, Outcome::Published), Notice::Complete);
        assert_eq!(q.state.lock().unwrap().failures, 0);
        assert!(q.observations().1.is_empty());
    }
    #[tokio::test]
    async fn fenced_names_and_periodic_full_scan_cannot_be_overwritten_by_scoped_success() {
        let q = Queue::new(Duration::from_millis(1), SECOND * 30);
        q.observe(Some(Path::new("a.ts")));
        let first = timeout(SECOND, q.next_batch()).await.unwrap();
        q.observe(Some(Path::new("b.ts")));
        assert_eq!(first.paths.as_deref(), Some(&["a.ts".to_owned()][..]));
        let midpoint = q.state.lock().unwrap().periodic;
        q.finish_as(first.fence, Outcome::Published, false);
        assert_eq!(q.state.lock().unwrap().periodic, midpoint);
        {
            let mut s = q.state.lock().unwrap();
            s.periodic = Instant::now();
        }
        let periodic = timeout(SECOND, q.next_batch()).await.unwrap();
        assert!(periodic.paths.is_none());
        q.observe(None);
        q.finish_as(periodic.fence, Outcome::Published, true);
        assert!(q.observations().0);
        let late = timeout(SECOND, q.next_batch()).await.unwrap();
        assert!(late.paths.is_none());
        q.finish_as(late.fence, Outcome::Published, true);
        assert_eq!(q.observations(), (false, vec![]));
    }
    #[tokio::test]
    async fn repeated_real_waits_degrade_to_bounded_full_repair_not_stop_or_spin() {
        let q = Queue::new(Duration::from_millis(1), SECOND * 3600);
        q.observe(Some(Path::new("a.ts")));
        for _ in 0..=MAX_PROMPT_RETRIES {
            let batch = timeout(SECOND, q.next_batch()).await.unwrap();
            q.finish_as(batch.fence, Outcome::Busy, false);
        }
        assert!(q.degraded());
        assert_eq!(q.observations(), (true, vec![]));
        let receipt = q.read_receipt();
        assert_eq!(receipt["namedPending"], serde_json::Value::Null);
        for key in ["fullReconcilePending", "retryPending", "degraded"] {
            assert_eq!(receipt[key], true);
        }

        {
            let s = q.state.lock().unwrap();
            let delay = s.retry.unwrap().saturating_duration_since(Instant::now());
            assert!(delay > SECOND * 29 && delay <= SECOND * 30);
        }
        q.observe(Some(Path::new("b.ts")));
        assert!(timeout(Duration::from_millis(20), q.next_batch())
            .await
            .is_err());
        q.state.lock().unwrap().retry = Some(Instant::now());
        let repair = timeout(SECOND, q.next_batch()).await.unwrap();
        assert!(repair.paths.is_none());
        assert_eq!(q.read_receipt()["publicationRunning"], true);
        q.finish_as(repair.fence, Outcome::Published, true);
        assert!(!q.degraded());
        assert_eq!(q.observations(), (false, vec![]));
        let receipt = q.read_receipt();
        assert_eq!(receipt["namedPending"], 0);
        for key in [
            "fullReconcilePending",
            "publicationRunning",
            "retryPending",
            "degraded",
        ] {
            assert_eq!(receipt[key], false);
        }
    }
}

#[cfg(test)]
#[tokio::test]
async fn explicit_debounce_window_is_not_shortened_for_single_file() {
    // Check stored scheduler deadline deterministically without relying on a slow host.
    let quiet = Duration::from_secs(2);
    let implicit = Queue::new(quiet, Duration::from_secs(60));
    let explicit = Queue::with_small_batch_policy(quiet, Duration::from_secs(60), false);
    let start = Instant::now();
    for q in [&implicit, &explicit] {
        q.observe(Some(Path::new("src/new.ts")));
    }
    let a = implicit.state.lock().unwrap().due.unwrap();
    let b = explicit.state.lock().unwrap().due.unwrap();
    assert!(a <= Instant::now() + Duration::from_millis(300));
    assert!(b >= start + quiet);
    assert!(b.duration_since(a).as_millis() >= 1700);
}

#[cfg(test)]
#[test]
fn observation_counts_named_and_full_without_path_or_freshness_claim() {
    let q = Queue::new(Duration::from_secs(3), Duration::from_secs(60));
    q.observe(Some(Path::new("private-name.ts")));
    let v = q.read_receipt();
    assert_eq!(v["namedPending"], 1);
    assert_eq!(v["observationIsNotFreshnessProof"], true);
    assert!(!v.to_string().contains("private-name"));
    q.observe(None);
    let v = q.read_receipt();
    assert!(v["namedPending"].is_null());
    assert_eq!(v["fullReconcilePending"], true);
    assert!(!v.to_string().contains("private-name"));
}
