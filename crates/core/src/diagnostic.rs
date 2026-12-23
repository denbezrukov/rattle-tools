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
    UnclosedBrace,
    UnexpectedBrace,
    ExpectedLineBreak,
    UnbalancedGuest,
    UnbalancedGroup,
    BodyBoundary,
    ExpectedExpression,
    BodySourceMismatch,
    ExpectedBody,
    ExpectedParameters,
    TokenLimit,
    NestingLimit,
    SourceTooLarge,
    InvalidDeclaration,
    InvalidEquation,
    InvalidLayout,
    InvalidDelimiter,
    UnsupportedExport,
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
            Self::UnclosedBrace => ("syntax.unclosedBrace", "Expected a closing brace"),
            Self::UnexpectedBrace => ("syntax.unexpectedBrace", "Unexpected closing brace"),
            Self::ExpectedLineBreak => (
                "syntax.expectedLineBreak",
                "A multiline AnTT region must start with a line break",
            ),
            Self::UnbalancedGuest => (
                "syntax.unbalancedGuest",
                "Unclosed delimiter in AnTT region",
            ),
            Self::UnbalancedGroup => ("syntax.unbalancedGroup", "Unbalanced Rattle delimiters"),
            Self::BodyBoundary => (
                "syntax.bodyBoundary",
                "Rattle and AnTT disagree on the end of this body",
            ),
            Self::ExpectedParameters => (
                "syntax.expectedParameters",
                "Expected a function parameter list",
            ),
            Self::ExpectedExpression => (
                "syntax.expectedExpression",
                "Expected an argument before this comma",
            ),
            Self::BodySourceMismatch => (
                "scope.unsupported",
                "The parsed file belongs to different source text",
            ),
            Self::ExpectedBody => ("syntax.expectedBody", "Expected a body or semicolon"),
            Self::TokenLimit => ("resource.limit", "Token limit exceeded"),
            Self::NestingLimit => ("resource.limit", "Nesting limit exceeded"),
            Self::InvalidDeclaration => (
                "syntax.declaration",
                "Incomplete or invalid AnTT declaration",
            ),
            Self::InvalidEquation => ("syntax.equation", "Expected an equation body"),
            Self::InvalidLayout => (
                "syntax.layout",
                "Invalid indentation for an AnTT declaration",
            ),
            Self::InvalidDelimiter => ("syntax.delimiter", "Unbalanced AnTT delimiters"),
            Self::UnsupportedExport => (
                "scope.unsupported",
                "This declaration may provide additional public names",
            ),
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
