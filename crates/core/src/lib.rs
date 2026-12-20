//! Portable analysis of Rattle and AnTT source text.

#![forbid(unsafe_code)]

mod text;

pub use text::{FileId, RangeError, Span, TargetId};
