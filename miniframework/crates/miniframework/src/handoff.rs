use std::sync::Mutex;

/// Finished TLS sessions, from the handshake task to the serving loop.
///
/// A mutex-guarded queue, not `std::sync::mpsc::sync_channel`: that channel
/// is lock-free, and its `try_recv` spins while a sender is between claiming
/// a slot and publishing it. On one core, with the receiver at a higher
/// priority than the sender (the C6 profile: serving task 5, handshakes 4),
/// a sender preempted at that moment never runs again; the serving task
/// spun in `try_recv` and the task watchdog fired (October 17, 2026). A
/// FreeRTOS mutex inherits priority instead, and the receiver only ever
/// `try_lock`s, so the serving loop never waits on the handshake task.
pub(crate) struct Handoff<T> {
    queue: Mutex<std::collections::VecDeque<T>>,
    capacity: usize,
}

impl<T> Handoff<T> {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            queue: Mutex::new(std::collections::VecDeque::with_capacity(capacity)),
            capacity,
        }
    }

    /// Queues a session; gives it back when the queue is full.
    #[cfg_attr(not(feature = "tls"), allow(dead_code))]
    pub(crate) fn try_send(&self, socket: T) -> Result<(), T> {
        let mut queue = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        if queue.len() >= self.capacity {
            return Err(socket);
        }
        queue.push_back(socket);
        Ok(())
    }

    /// A queued session only when the serving task can admit it now.
    /// Never wait for the lock on the serving task.
    pub(crate) fn try_recv_if(&self, room: bool) -> Option<T> {
        if !room {
            return None;
        }
        match self.queue.try_lock() {
            Ok(mut queue) => queue.pop_front(),
            Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner().pop_front(),
            Err(std::sync::TryLockError::WouldBlock) => None,
        }
    }
    /// Conservative on lock contention: a restart must not discard sessions.
    pub(crate) fn is_empty(&self) -> bool {
        match self.queue.try_lock() {
            Ok(queue) => queue.is_empty(),
            Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner().is_empty(),
            Err(std::sync::TryLockError::WouldBlock) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_queue_returns_ownership_and_retry_preserves_order() {
        let handoff = Handoff::new(2);
        assert!(handoff.try_send(1).is_ok());
        assert!(handoff.try_send(2).is_ok());
        let held = handoff.try_send(3).unwrap_err();
        assert_eq!(handoff.try_recv_if(false), None);
        assert!(!handoff.is_empty());
        assert_eq!(handoff.try_recv_if(true), Some(1));
        assert!(handoff.try_send(held).is_ok());
        assert_eq!(handoff.try_recv_if(true), Some(2));
        assert_eq!(handoff.try_recv_if(true), Some(3));
        assert!(handoff.is_empty());
    }

    #[test]
    fn busy_sender_never_blocks_serving_or_claims_restart_is_drained() {
        let handoff = Handoff::new(2);
        assert!(handoff.try_send(1).is_ok());
        let lock = handoff.queue.lock().unwrap();
        assert_eq!(handoff.try_recv_if(true), None);
        assert!(!handoff.is_empty());
        drop(lock);
        assert_eq!(handoff.try_recv_if(true), Some(1));
        assert!(handoff.is_empty());
    }
}
