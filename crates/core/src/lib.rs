//! Portable analysis of Rattle and AnTT source text.

#![forbid(unsafe_code)]

mod antt;
mod antt_lexer;
mod diagnostic;
mod exports;
mod positions;
mod rattle_lexer;
mod text;
mod tokens;

pub use diagnostic::{Diagnostic, DiagnosticCause, Severity};
pub use exports::{Export, SpecIndex, index_spec};
pub use positions::{LineIndex, Position};
pub use text::{FileId, RangeError, Span, TargetId};
pub use tokens::{Language, Lexed, Limits, Token, TokenCursor, TokenKind, lex};
