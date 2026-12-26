//! Filesystem and session boundary for the Rattle Tools pair workflow.
#![forbid(unsafe_code)]

mod disk;
mod pair;
mod revision;
mod scheduler;
mod session;
mod snapshot;

pub use pair::{InputError, MAX_INPUT_BYTES, PairFile, PairRoot};
pub use rattle_tools_core::*;
pub use revision::Stamp;
pub use scheduler::{Cancellation, Completed, PublishError, Work};
pub use session::{Event, Session};
pub use snapshot::Snapshot;
