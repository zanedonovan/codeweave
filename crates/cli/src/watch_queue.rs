//! Process-local scheduling hints for atomic source publication. Empty is not proof of freshness.
use std::{
    collections::BTreeMap,
    path::{Component, Path},
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{sync::Notify, time::Instant};
mod backend;
pub(crate) use backend::Action as SubscriptionAction;
use backend::{Backend, Work, POLLING_INTERVAL};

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
    backend: Backend,
}

fn advance(s: &mut State) -> u64 {
    s.generation = s
        .generation
        .checked_add(1)
        .expect("watch generation exhausted");
    s.generation
}

/// Names, if present, were copied under the same lock as the generation fence.
pub struct Batch {
    pub fence: u64,
    pub paths: Option<Vec<String>>,
}
pub struct Queue {
    state: Mutex<State>,
    changed: Notify,
    backend_changed: Notify,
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
                backend: Backend::default(),
            }),
            changed: Notify::new(),
            backend_changed: Notify::new(),
            quiet,
            interval,
            fast_small_default,
        }
    }
    /// Receives only a root-relative notification; unknown path or overflow means rescan.
    /// Standalone scheduler tests/probes have no enrolled native subscription.
    #[cfg(any(test, feature = "verification-probes"))]
    pub fn observe(&self, path: Option<&Path>) {
        self.observe_current(None, path);
    }
    pub(crate) fn observe_subscription(&self, epoch: u64, path: Option<&Path>) {
        self.observe_current(Some(epoch), path);
    }
    pub(crate) fn accepts_subscription(&self, epoch: u64) -> bool {
        self.state
            .lock()
            .expect("watch scheduler poisoned")
            .backend
            .accepts(epoch)
    }
    fn observe_current(&self, epoch: Option<u64>, path: Option<&Path>) {
        let path = path.and_then(|p| {
            let text = p.to_str()?;
            (!text.is_empty()
                && text.len() <= MAX_PATH_BYTES
                && p.components().all(|c| matches!(c, Component::Normal(_))))
            .then_some(text)
        });
        let mut s = self.state.lock().expect("watch scheduler poisoned");
        if epoch.is_some_and(|e| !s.backend.accepts(e)) {
            return;
        }
        let g = advance(&mut s);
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
    fn force_backend_full(&self, s: &mut State, now: Instant) -> u64 {
        let g = advance(s);
        s.paths.clear();
        s.full = Some(g);
        let due = now + self.quiet.min(POLLING_INTERVAL);
        s.due = Some(s.due.map_or(due, |old| old.min(due)));
        s.periodic = s.periodic.min(now + self.interval.min(POLLING_INTERVAL));
        g
    }
    pub(crate) fn begin_subscription(&self, previous: Option<u64>) -> Option<u64> {
        let mut s = self.state.lock().expect("watch scheduler poisoned");
        s.backend.begin(previous, Instant::now())
    }
    pub(crate) fn subscription_registered(&self, epoch: u64) -> bool {
        let mut s = self.state.lock().expect("watch scheduler poisoned");
        if !s.backend.registering(epoch) {
            return false;
        }
        let fence = self.force_backend_full(&mut s, Instant::now());
        s.backend.registered(fence);
        drop(s);
        self.changed.notify_one();
        true
    }
    pub(crate) fn live_subscription(&self, epoch: u64) -> bool {
        self.state
            .lock()
            .expect("watch scheduler poisoned")
            .backend
            .live(epoch)
    }
    pub(crate) fn subscription_reconciled(&self) -> bool {
        self.state
            .lock()
            .expect("watch scheduler poisoned")
            .backend
            .reconciled()
    }
    pub(crate) fn subscription_fault(&self, epoch: u64) -> bool {
        let mut s = self.state.lock().expect("watch scheduler poisoned");
        let now = Instant::now();
        if !s.backend.fault(epoch, now) {
            return false;
        }
        self.force_backend_full(&mut s, now);
        drop(s);
        self.backend_changed.notify_one();
        self.changed.notify_one();
        true
    }
    pub(crate) fn subscription_retirement_due(&self, epoch: u64) -> bool {
        self.state
            .lock()
            .expect("watch scheduler poisoned")
            .backend
            .work(Instant::now())
            == Work::Action(SubscriptionAction::Retire(epoch))
    }
    pub(crate) fn subscription_retired(&self, epoch: u64) -> bool {
        let mut s = self.state.lock().expect("watch scheduler poisoned");
        if !s.backend.retired(epoch) {
            return false;
        }
        drop(s);
        self.backend_changed.notify_one();
        true
    }
    /// Single supervisor, observational action until it actually retires or
    /// starts the backend. A canceled select branch cannot lose an action.
    pub(crate) async fn next_subscription_action(&self) -> SubscriptionAction {
        loop {
            let work = self
                .state
                .lock()
                .expect("watch scheduler poisoned")
                .backend
                .work(Instant::now());
            match work {
                Work::Action(action) => return action,
                Work::WaitUntil(deadline) => {
                    tokio::select! { _=self.backend_changed.notified()=>(),_=tokio::time::sleep_until(deadline)=>() }
                }
                Work::Idle => self.backend_changed.notified().await,
            }
        }
    }
    /// First reconciliation is run by startup before service readiness, with
    /// exactly the same publication fence as all later asynchronous batches.
    pub(crate) fn initial_batch(&self, epoch: u64) -> Option<Batch> {
        let mut s = self.state.lock().expect("watch scheduler poisoned");
        if !s.backend.live(epoch) || s.in_flight.is_some() {
            return None;
        }
        let fence = s.generation;
        s.in_flight = Some(fence);
        s.due = None;
        Some(Batch { fence, paths: None })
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
                    let paths = (s.full.is_none()
                        && !s.paths.is_empty()
                        && !s.backend.uncertain()
                        && s.periodic > Instant::now())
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
            s.backend.full_published(fence);
            let interval = if s.backend.uncertain() {
                self.interval.min(POLLING_INTERVAL)
            } else {
                self.interval
            };
            s.periodic = now + interval;
        }
        if outcome == Outcome::Published {
            s.paths.retain(|_, entry| entry.generation > fence);
            if full_scan && s.full.is_some_and(|g| g <= fence) {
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
            "subscriptionState": s.backend.state(),
            "subscriptionRetryPending": s.backend.retry_pending(),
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

#[cfg(test)]
mod subscription_tests {
    use super::*;
    use tokio::time::timeout;
    const SHORT: Duration = Duration::from_millis(25);
    const SECOND: Duration = Duration::from_secs(1);

    fn started(q: &Queue) -> (u64, Batch) {
        let epoch = q.begin_subscription(None).unwrap();
        assert_eq!(q.read_receipt()["subscriptionState"], "starting");
        assert!(q.subscription_registered(epoch));
        let batch = q.initial_batch(epoch).unwrap();
        (epoch, batch)
    }

    #[tokio::test]
    async fn successful_publication_never_repairs_a_faulted_or_superseded_subscription() {
        let q = Queue::new(SHORT, SECOND * 3600);
        assert_eq!(q.read_receipt()["subscriptionState"], "untracked");
        let (old, initial) = started(&q);
        // A fault after capture must survive an otherwise successful full scan.
        assert!(q.subscription_fault(old));
        q.finish_as(initial.fence, Outcome::Published, true);
        assert_eq!(q.read_receipt()["subscriptionState"], "recovering");
        assert_eq!(q.read_receipt()["fullReconcilePending"], true);
        assert_eq!(q.read_receipt()["degraded"], false);
        assert_eq!(
            q.next_subscription_action().await,
            SubscriptionAction::Retire(old)
        );
        assert!(q.subscription_retired(old));
        let generation = q.state.lock().unwrap().generation;
        q.observe_subscription(old, Some(Path::new("private-old.ts")));
        assert!(!q.subscription_fault(old));
        assert_eq!(q.state.lock().unwrap().generation, generation);
        // Full polling while no backend is registered may update the graph,
        // but the subscription receipt remains uncertain and polling is capped.
        let poll = timeout(SECOND, q.next_batch()).await.unwrap();
        assert!(poll.paths.is_none());
        q.finish_as(poll.fence, Outcome::Published, true);
        let receipt = q.read_receipt();
        assert_eq!(receipt["subscriptionState"], "polling");
        assert_eq!(receipt["subscriptionRetryPending"], true);
        assert_eq!(receipt["fullReconcilePending"], false);
        assert!(q.state.lock().unwrap().periodic <= Instant::now() + SECOND * 30);
        assert!(timeout(SHORT, q.next_subscription_action()).await.is_err());
        assert_eq!(
            timeout(SECOND * 2, q.next_subscription_action())
                .await
                .unwrap(),
            SubscriptionAction::Rearm(old)
        );
        let new = q.begin_subscription(Some(old)).unwrap();
        assert_ne!(old, new);
        assert!(q.subscription_registered(new));
        q.observe_subscription(old, None);
        assert!(!q.subscription_fault(old));
        assert_eq!(q.read_receipt()["subscriptionState"], "reconciling");
        let repair = timeout(SECOND, q.next_batch()).await.unwrap();
        assert!(repair.paths.is_none());
        q.finish_as(repair.fence, Outcome::Published, true);
        assert_eq!(q.read_receipt()["subscriptionState"], "subscribed");
        assert_eq!(q.read_receipt()["subscriptionRetryPending"], false);
        assert!(q.state.lock().unwrap().periodic >= Instant::now() + SECOND * 3590);
        assert!(q.read_receipt().to_string().len() <= 512);
        assert!(!q.read_receipt().to_string().contains("private-old"));
    }

    #[tokio::test]
    async fn registration_epoch_requires_new_full_and_fault_retry_is_not_postponed() {
        let q = Queue::new(SHORT, SECOND * 60);
        let (old, initial) = started(&q);
        assert!(q.begin_subscription(None).is_none());
        // Partial/scoped publication cannot certify the first registration.
        q.finish_as(initial.fence, Outcome::Published, false);
        assert_eq!(q.read_receipt()["subscriptionState"], "reconciling");
        assert_eq!(q.read_receipt()["fullReconcilePending"], true);
        assert!(q.subscription_fault(old));
        let first = q.state.lock().unwrap().backend.work(Instant::now());
        assert_eq!(first, Work::Action(SubscriptionAction::Retire(old)));
        assert_eq!(
            q.next_subscription_action().await,
            SubscriptionAction::Retire(old)
        );
        // Merely polling an action does not consume it; the actual retirement
        // must be acknowledged by its single owner.
        assert_eq!(
            q.next_subscription_action().await,
            SubscriptionAction::Retire(old)
        );
        assert!(q.subscription_retired(old));
        assert!(!q.subscription_retired(old));
        let due = q.state.lock().unwrap().backend.work(Instant::now());
        assert!(matches!(due, Work::WaitUntil(_)));
        for _ in 0..5 {
            assert!(!q.subscription_fault(old));
            q.observe_subscription(old, None);
        }
        assert_eq!(q.state.lock().unwrap().backend.work(Instant::now()), due);
        assert!(q.begin_subscription(Some(old)).is_none());
        assert_eq!(
            timeout(SECOND * 2, q.next_subscription_action())
                .await
                .unwrap(),
            SubscriptionAction::Rearm(old)
        );
        let new = q.begin_subscription(Some(old)).unwrap();
        assert!(q.begin_subscription(Some(old)).is_none());
        assert!(q.subscription_fault(new)); // failed registration; no success witness
        assert!(!q.subscription_registered(new));
        assert!(q.subscription_retired(new));
        let retry = q.state.lock().unwrap().backend.work(Instant::now());
        let Work::WaitUntil(deadline) = retry else {
            panic!("expected bounded second retry")
        };
        assert!(deadline.saturating_duration_since(Instant::now()) > SECOND);
        assert!(deadline.saturating_duration_since(Instant::now()) <= SECOND * 2);
    }
}
