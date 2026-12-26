//! Filesystem and session boundary for the Rattle Tools pair workflow.
#![forbid(unsafe_code)]

mod disk;
mod pair;

pub use pair::{InputError, MAX_INPUT_BYTES, PairFile, PairRoot};
pub use rattle_tools_core::*;
