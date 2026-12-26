use crate::Span;

/// A file was selected but its contents were not available to this analysis.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unavailable {
    Missing,
    Denied,
    OutsideRoot,
    NotRegular,
    Aliased,
    InvalidUtf8,
    TooLarge,
    Io,
}

impl Unavailable {
    pub fn message(self) -> &'static str {
        match self {
            Self::Missing => "The selected file is missing",
            Self::Denied => "Permission to read the selected file was denied",
            Self::OutsideRoot => "The selected path is outside the authorized folder",
            Self::NotRegular => "The selected path does not identify a regular file",
            Self::Aliased => "A link or alias prevents a unique input selection",
            Self::InvalidUtf8 => "The selected file is not valid UTF-8",
            Self::TooLarge => "The selected file exceeds the input size limit",
            Self::Io => "The selected file could not be read",
        }
    }
}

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
    Unavailable(Unavailable),
    MissingMember,
    AmbiguousMember,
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
            Self::Unavailable(reason) => ("scope.unavailable", reason.message()),
            Self::MissingMember => (
                "spec.missingMember",
                "No public specification member with this name",
            ),
            Self::AmbiguousMember => (
                "spec.ambiguousMember",
                "More than one public signature has this name",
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
