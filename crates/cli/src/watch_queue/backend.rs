//! One native subscription's bounded observation epoch. Graph publication is
//! an independent fence: even a successful full read cannot repair a dead watcher.
use std::time::Duration;
use tokio::time::Instant;

pub(super) const POLLING_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Action {
    Retire(u64),
    Rearm(u64),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Work {
    Action(Action),
    WaitUntil(Instant),
    Idle,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Untracked,
    Starting,
    Reconciling {
        fence: u64,
    },
    Subscribed,
    Faulted {
        retired: bool,
        retry_at: Instant,
    },
}
#[derive(Debug, Default)]
pub(super) struct Backend {
    epoch: u64,
    failures: u8,
    phase: Phase,
}
impl Backend {
    /// A registration starts only once and a retry belongs to exactly the
    /// retired previous epoch. This is called by the single supervisor.
    pub(super) fn begin(&mut self, previous: Option<u64>, now: Instant) -> Option<u64> {
        let allowed = match (self.phase, previous) {
            (Phase::Untracked, None) => true,
            (
                Phase::Faulted {
                    retired: true,
                    retry_at,
                },
                Some(e),
            ) => e == self.epoch && retry_at <= now,
            _ => false,
        };
        if !allowed {
            return None;
        }
        self.epoch = self
            .epoch
            .checked_add(1)
            .expect("watch subscription epoch exhausted");
        self.phase = Phase::Starting;
        Some(self.epoch)
    }
    pub(super) fn accepts(&self, epoch: u64) -> bool {
        epoch == self.epoch
            && matches!(
                self.phase,
                Phase::Starting | Phase::Reconciling { .. } | Phase::Subscribed
            )
    }
    pub(super) fn registering(&self, epoch: u64) -> bool {
        self.epoch == epoch && self.phase == Phase::Starting
    }
    pub(super) fn registered(&mut self, fence: u64) {
        debug_assert_eq!(self.phase, Phase::Starting);
        self.phase = Phase::Reconciling { fence };
    }
    pub(super) fn live(&self, epoch: u64) -> bool {
        self.epoch == epoch && matches!(self.phase, Phase::Reconciling { .. } | Phase::Subscribed)
    }
    /// A fault atomically invalidates all further callbacks of that epoch.
    /// Repeated errors cannot reschedule an existing retry or allocate a backend.
    pub(super) fn fault(&mut self, epoch: u64, now: Instant) -> bool {
        if !self.accepts(epoch) {
            return false;
        }
        self.failures = self.failures.saturating_add(1);
        let delay = Duration::from_secs(1u64 << u32::from((self.failures - 1).min(5)))
            .min(POLLING_INTERVAL);
        self.phase = Phase::Faulted {
            retired: false,
            retry_at: now + delay,
        };
        true
    }
    pub(super) fn retired(&mut self, epoch: u64) -> bool {
        if epoch != self.epoch {
            return false;
        }
        let Phase::Faulted {
            retired: false,
            retry_at,
        } = self.phase
        else {
            return false;
        };
        self.phase = Phase::Faulted {
            retired: true,
            retry_at,
        };
        true
    }
    /// Pure observation. A canceled select branch cannot consume a transition.
    pub(super) fn work(&self, now: Instant) -> Work {
        match self.phase {
            Phase::Faulted { retired: false, .. } => Work::Action(Action::Retire(self.epoch)),
            Phase::Faulted {
                retired: true,
                retry_at,
            } if retry_at <= now => Work::Action(Action::Rearm(self.epoch)),
            Phase::Faulted {
                retired: true,
                retry_at,
            } => Work::WaitUntil(retry_at),
            _ => Work::Idle,
        }
    }
    pub(super) fn full_published(&mut self, fence: u64) {
        if matches!(self.phase, Phase::Reconciling { fence: required } if fence >= required) {
            self.phase = Phase::Subscribed;
            self.failures = 0;
        }
    }
    /// Untracked queues are used by standalone scheduler callers/probes; do
    /// not invent subscription coverage or alter their normal periodic policy.
    pub(super) fn uncertain(&self) -> bool {
        !matches!(self.phase, Phase::Untracked | Phase::Subscribed)
    }
    pub(super) fn reconciled(&self) -> bool {
        self.phase == Phase::Subscribed
    }
    pub(super) fn state(&self) -> &'static str {
        match self.phase {
            Phase::Untracked => "untracked",
            Phase::Starting => "starting",
            Phase::Faulted { retired: false, .. } => "recovering",
            Phase::Faulted { retired: true, .. } => "polling",
            Phase::Reconciling { .. } => "reconciling",
            Phase::Subscribed => "subscribed",
        }
    }
    pub(super) fn retry_pending(&self) -> bool {
        matches!(self.phase, Phase::Faulted { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_cap_and_epoch_fence_are_independent_of_full_publication() {
        let mut b = Backend::default();
        let mut now = Instant::now();
        let mut epoch = b.begin(None, now).unwrap();
        for delay in [1, 2, 4, 8, 16, 30, 30, 30] {
            assert!(b.fault(epoch, now));
            b.full_published(u64::MAX);
            assert!(!b.reconciled());
            assert!(b.retired(epoch));
            assert_eq!(
                b.work(now),
                Work::WaitUntil(now + Duration::from_secs(delay))
            );
            now += Duration::from_secs(delay);
            assert_eq!(b.work(now), Work::Action(Action::Rearm(epoch)));
            epoch = b.begin(Some(epoch), now).unwrap();
        }
        b.registered(12);
        b.full_published(11);
        assert_eq!(b.state(), "reconciling");
        b.full_published(12);
        assert!(b.reconciled());
        assert!(b.fault(epoch, now));
        assert!(b.retired(epoch));
        assert_eq!(b.work(now), Work::WaitUntil(now + Duration::from_secs(1)));
    }
}
