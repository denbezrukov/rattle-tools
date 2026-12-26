use crate::{Session, Snapshot, Stamp};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

const PENDING: u8 = 0;
const CANCELLED: u8 = 1;
const DECIDED: u8 = 2;

/// A handle to one computation. Clones share a single final decision.
#[derive(Clone)]
pub struct Cancellation(Arc<AtomicU8>);

impl Cancellation {
    /// Returns true only for the cancellation that wins before publication.
    pub fn cancel(&self) -> bool {
        self.decide(CANCELLED)
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire) == CANCELLED
    }

    fn decide(&self, state: u8) -> bool {
        self.0
            .compare_exchange(PENDING, state, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
}

/// A single-use snapshot for an immutable worker. Capture cursor positions
/// alongside this job, never by looking up a later snapshot.
#[must_use]
pub struct Work {
    snapshot: Snapshot,
    cancellation: Cancellation,
}

impl Work {
    pub fn cancellation(&self) -> Cancellation {
        self.cancellation.clone()
    }

    /// Skip work already cancelled. A worker can check the same token between
    /// phases. Publication checks it again even if the worker never does.
    pub fn run<T>(self, compute: impl FnOnce(&Snapshot, &Cancellation) -> T) -> Completed<T> {
        let value = (!self.cancellation.is_cancelled())
            .then(|| compute(&self.snapshot, &self.cancellation));
        Completed {
            stamp: self.snapshot.stamp().clone(),
            cancellation: self.cancellation,
            value,
        }
    }
}

/// Sealed until the owner checks the result. The stamp alone retains no text.
#[must_use]
pub struct Completed<T> {
    stamp: Stamp,
    cancellation: Cancellation,
    value: Option<T>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PublishError {
    Cancelled,
    ContentModified,
}

impl Session {
    /// Bind one request to the exact pair visible at dispatch.
    pub fn work(&self) -> Work {
        Work {
            snapshot: self.snapshot(),
            cancellation: Cancellation(Arc::new(AtomicU8::new(PENDING))),
        }
    }

    /// Decide once, then send while the same owner still excludes edits.
    /// A concurrent cancellation either wins here or observes a terminal
    /// decision. Cancellation takes precedence over a stale revision.
    pub fn publish<T, R>(
        &mut self,
        completed: Completed<T>,
        send: impl FnOnce(T) -> R,
    ) -> Result<R, PublishError> {
        if !completed.cancellation.decide(DECIDED) {
            return Err(PublishError::Cancelled);
        }
        if !self.is_current(&completed.stamp) {
            return Err(PublishError::ContentModified);
        }
        let value = completed
            .value
            .expect("only cancelled jobs can skip computation");
        Ok(send(value))
    }
}
