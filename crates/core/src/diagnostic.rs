use crate::Span;

/// A finding relative to one immutable input. Pair analysis supplies file identity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub span: Span,
    pub message: &'static str,
    pub cause: DiagnosticCause,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Severity {
    Error,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiagnosticCause {
    UnterminatedComment,
    UnterminatedString,
    UnterminatedCharacter,
    UnterminatedName,
    TokenLimit,
    NestingLimit,
    SourceTooLarge,
}

impl DiagnosticCause {
    pub(crate) fn at(self, span: Span) -> Diagnostic {
        let (code, message) = match self {
            Self::UnterminatedComment => ("syntax.unterminatedComment", "Unclosed block comment"),
            Self::UnterminatedString => ("syntax.unterminatedString", "Unclosed string"),
            Self::UnterminatedCharacter => {
                ("syntax.unterminatedCharacter", "Unclosed character literal")
            }
            Self::UnterminatedName => ("syntax.unterminatedName", "Unclosed escaped name"),
            Self::TokenLimit => ("resource.limit", "Token limit exceeded"),
            Self::NestingLimit => ("resource.limit", "Nesting limit exceeded"),
            Self::SourceTooLarge => ("resource.limit", "Source exceeds the 32-bit byte range"),
        };
        Diagnostic {
            code,
            severity: Severity::Error,
            span,
            message,
            cause: self,
        }
    }
}
