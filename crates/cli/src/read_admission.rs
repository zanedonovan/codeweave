//! Bounded operator-selected waiting; active permit ownership stays with the caller or worker.
use std::{sync::Arc, time::Duration};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, TryAcquireError};
use tokio_util::sync::CancellationToken;

pub(crate) const PENDING_LIMIT: usize = 8;
pub(crate) const WAIT_LIMIT: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Denial {
    Busy,
    Cancelled,
}

#[derive(Clone)]
pub(crate) struct ReadAdmission {
    active: Arc<Semaphore>,
    pending: Option<Arc<Semaphore>>,
}

impl ReadAdmission {
    pub(crate) fn new(active: Arc<Semaphore>, queue_reads: bool) -> Self {
        Self {
            active,
            pending: queue_reads.then(|| Arc::new(Semaphore::new(PENDING_LIMIT))),
        }
    }

    /// Configure only before serving/cloning a handler. Clones share pending capacity.
    pub(crate) fn with_queue(mut self, enabled: bool) -> Self {
        self.pending = enabled.then(|| Arc::new(Semaphore::new(PENDING_LIMIT)));
        self
    }

    #[cfg(test)]
    pub(crate) fn pending_available(&self) -> Option<usize> {
        self.pending.as_ref().map(|slots| slots.available_permits())
    }

    pub(crate) async fn acquire(
        &self,
        ct: Option<&CancellationToken>,
    ) -> Result<OwnedSemaphorePermit, Denial> {
        let cancelled = || ct.is_some_and(CancellationToken::is_cancelled);
        match self.active.clone().try_acquire_owned() {
            Ok(permit) => {
                if cancelled() {
                    return Err(Denial::Cancelled);
                }
                return Ok(permit);
            }
            Err(TryAcquireError::Closed) => return Err(Denial::Busy),
            Err(TryAcquireError::NoPermits) => {}
        }
        // Preserve the default immediate busy disposition, including a filled
        // pool whose caller is already cancelled. Only opted-in requests wait.
        let pending_slots = self.pending.as_ref().ok_or(Denial::Busy)?;
        if cancelled() {
            return Err(Denial::Cancelled);
        }
        let pending = pending_slots
            .clone()
            .try_acquire_owned()
            .map_err(|_| Denial::Busy)?;
        let wait = tokio::time::timeout(WAIT_LIMIT, self.active.clone().acquire_owned());
        let result = if let Some(token) = ct {
            tokio::select! { biased; _ = token.cancelled() => return Err(Denial::Cancelled), result = wait => result }
        } else {
            wait.await
        };
        drop(pending);
        let permit = result
            .map_err(|_| Denial::Busy)?
            .map_err(|_| Denial::Busy)?;
        if cancelled() {
            return Err(Denial::Cancelled);
        }
        Ok(permit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn pending_count(gate: &ReadAdmission, expected: usize) {
        tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if gate.pending.as_ref().unwrap().available_permits() == expected {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn default_is_fail_fast_and_preserves_cancellation_precedence() {
        let active = Arc::new(Semaphore::new(1));
        let gate = ReadAdmission::new(active.clone(), false);
        let permit = gate.acquire(None).await.unwrap();
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        assert_eq!(
            gate.acquire(Some(&cancelled)).await.unwrap_err(),
            Denial::Busy
        );
        assert_eq!(gate.acquire(None).await.unwrap_err(), Denial::Busy);
        drop(permit);
        assert_eq!(
            gate.acquire(Some(&cancelled)).await.unwrap_err(),
            Denial::Cancelled
        );
        assert_eq!(active.available_permits(), 1);
        active.close();
        assert_eq!(gate.acquire(None).await.unwrap_err(), Denial::Busy);
    }

    #[tokio::test]
    async fn bounded_waiting_releases_capacity_on_cancel_drop_and_admission() {
        let active = Arc::new(Semaphore::new(1));
        let gate = ReadAdmission::new(active.clone(), false).with_queue(true);
        let occupied = gate.acquire(None).await.unwrap();
        let mut queued = Vec::new();
        for n in 0..PENDING_LIMIT {
            let token = CancellationToken::new();
            let child = gate.clone();
            let work_token = token.clone();
            let task = tokio::spawn(async move { child.acquire(Some(&work_token)).await });
            queued.push((token, task));
            pending_count(&gate, PENDING_LIMIT - n - 1).await;
        }
        assert_eq!(active.available_permits(), 0);
        tokio::select! { biased; result = gate.acquire(None) => assert_eq!(result.unwrap_err(), Denial::Busy), _ = tokio::task::yield_now() => panic!("overcap request waited instead of failing immediately") }
        let (token, task) = queued.remove(0);
        token.cancel();
        assert_eq!(task.await.unwrap().unwrap_err(), Denial::Cancelled);
        pending_count(&gate, 1).await;
        let (_, task) = queued.pop().unwrap();
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        pending_count(&gate, 2).await;
        drop(occupied);
        for (_, task) in queued {
            let permit = task.await.unwrap().unwrap();
            assert_eq!(active.available_permits(), 0);
            drop(permit);
        }
        assert_eq!(active.available_permits(), 1);
        pending_count(&gate, PENDING_LIMIT).await;
    }

    #[tokio::test]
    async fn released_permit_is_reserved_for_the_polled_fifo_waiter() {
        let active = Arc::new(Semaphore::new(1));
        let gate = ReadAdmission::new(active.clone(), true);
        let occupied = gate.acquire(None).await.unwrap();
        let mut first = Box::pin(gate.acquire(None));
        tokio::select! { biased; _ = &mut first => panic!("first waiter completed early"), _ = tokio::task::yield_now() => {} }
        let mut second = Box::pin(gate.acquire(None));
        tokio::select! { biased; _ = &mut second => panic!("second waiter completed early"), _ = tokio::task::yield_now() => {} }
        drop(occupied);
        assert_eq!(active.available_permits(), 0);
        assert!(matches!(
            active.clone().try_acquire_owned(),
            Err(TryAcquireError::NoPermits)
        ));
        let first = first.await.unwrap();
        tokio::select! { biased; _ = &mut second => panic!("second bypassed first"), _ = tokio::task::yield_now() => {} }
        drop(first);
        let second = second.await.unwrap();
        assert_eq!(active.available_permits(), 0);
        drop(second);
        assert_eq!(active.available_permits(), 1);
        pending_count(&gate, PENDING_LIMIT).await;
    }

    #[tokio::test]
    async fn expired_waiter_never_receives_active_capacity() {
        let active = Arc::new(Semaphore::new(1));
        let gate = ReadAdmission::new(active.clone(), true);
        let occupied = gate.acquire(None).await.unwrap();
        let start = std::time::Instant::now();
        let err = tokio::time::timeout(Duration::from_secs(3), gate.acquire(None))
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(err, Denial::Busy);
        assert!(start.elapsed() >= WAIT_LIMIT);
        assert_eq!(active.available_permits(), 0);
        pending_count(&gate, PENDING_LIMIT).await;
        drop(occupied);
        assert!(gate.acquire(None).await.is_ok());
    }
}
