//! Portable analysis of Rattle and AnTT source text.

#![forbid(unsafe_code)]

mod analysis;
mod antt;
mod antt_lexer;
mod body;
mod diagnostic;
mod exports;
mod occurrences;
mod positions;
mod query;
mod rattle;
mod rattle_lexer;
mod regions;
mod text;
mod tokens;

pub use analysis::{
    Analysis, Coverage, DuplicateFileId, FileDiagnostic, FileInput, PairInput, Pass, PassCoverage,
    PassStatus, analyze,
};
pub use body::check_bodies;
pub use diagnostic::{Diagnostic, DiagnosticCause, Severity, Unavailable};
pub use exports::{Export, SpecIndex, index_spec};
pub use occurrences::{Site, collect_sites};
pub use positions::{LineIndex, Position};
pub use query::{Answer, FilePosition, Location, Lookup, Suggestion};
pub use rattle::{Item, ItemKind, RattleFile, parse_rattle};
pub use regions::{Region, RegionKind};
pub use text::{FileId, RangeError, Span, TargetId};
pub use tokens::{Language, Lexed, Limits, Token, TokenCursor, TokenKind, lex};
