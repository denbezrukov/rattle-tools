use crate::{Diagnostic, DiagnosticCause as Cause, Span, antt_lexer, rattle_lexer};

/// The lexical rules to use at the next token boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Language {
    Rattle,
    Antt,
    /// AnTT inside a Rattle region, using the host's delimiter rules.
    EmbeddedAntt,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    /// Includes whitespace and comments. The refusal tail and EOF are extra.
    pub max_tokens: usize,
    /// Maximum simultaneous open delimiters and nested block comments.
    pub max_nesting: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_tokens: 1_000_000,
            max_nesting: 256,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TokenKind {
    Whitespace,
    LineComment,
    BlockComment,
    Word,
    EscapedName,
    Number,
    Lifetime,
    StringLiteral,
    Character,
    Byte,
    Punctuation,
    /// An unrecognized character, a non-ASCII Rattle run or a malformed AnTT numeral.
    Unknown,
    /// An unterminated token. Its diagnostic covers these bytes.
    Damaged,
    /// Opaque remainder after a resource refusal. Never interpret it as code.
    Unscanned,
    /// A synthetic zero-width marker after the last source byte.
    Eof,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

#[derive(Debug)]
pub struct Lexed {
    pub tokens: Vec<Token>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Scan a single language. Use [`TokenCursor`] when the grammar selects embedded regions.
/// Inputs beyond the `u32` address space produce a resource diagnostic and no tokens.
pub fn lex(kind: Language, text: &str, limits: Limits) -> Lexed {
    let mut cursor = TokenCursor::new(text, limits);
    let tokens = std::iter::from_fn(|| cursor.next_token(kind)).collect();
    Lexed {
        tokens,
        diagnostics: cursor.diagnostics,
    }
}

/// One forward scan. Switching language retains file-relative spans and the same limits.
pub struct TokenCursor<'a> {
    text: &'a str,
    at: usize,
    previous: Option<TokenKind>,
    antt: Option<antt_lexer::Context>,
    limits: Limits,
    closers: Vec<Closer>,
    diagnostics: Vec<Diagnostic>,
    finished: bool,
}

impl<'a> TokenCursor<'a> {
    pub fn new(text: &'a str, limits: Limits) -> Self {
        let mut cursor = Self {
            text,
            at: 0,
            previous: None,
            antt: None,
            limits,
            closers: Vec::new(),
            diagnostics: Vec::new(),
            finished: false,
        };
        if u32::try_from(text.len()).is_err() {
            cursor
                .diagnostics
                .push(Cause::SourceTooLarge.at(cursor.span(0, 0)));
            cursor.finished = true;
        }
        cursor
    }

    pub(crate) fn depth(&self) -> usize {
        self.closers.len()
    }

    // The parser can recover at a known brace even if a nested expression
    // left a parenthesis open. Do not charge later items for that damage.
    pub(crate) fn finish_group(&mut self, host_depth: usize) -> bool {
        let balanced = self.closers.len() == host_depth;
        self.closers.truncate(host_depth);
        self.antt = None;
        balanced
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Returns each source leaf, then one empty EOF marker, then `None`.
    ///
    /// For input longer than `u32::MAX` bytes, this returns `None` immediately.
    /// [`Self::diagnostics`] reports [`SourceTooLarge`](crate::DiagnosticCause::SourceTooLarge).
    pub fn next_token(&mut self, language: Language) -> Option<Token> {
        if self.finished {
            return None;
        }
        let rest = &self.text[self.at..];
        if rest.is_empty() {
            self.finished = true;
            return Some(Token {
                kind: TokenKind::Eof,
                span: self.span(self.at, self.at),
            });
        }
        if self.limits.max_tokens == 0 {
            return Some(self.refuse(Cause::TokenLimit, self.at));
        }
        self.limits.max_tokens -= 1;

        let available = self.limits.max_nesting - self.closers.len();
        let scanned = match language {
            Language::Rattle => {
                // A later region must not inherit a guest's pending marker.
                self.antt = None;
                rattle_lexer::scan(rest, available)
            }
            Language::Antt | Language::EmbeddedAntt => self.antt.get_or_insert_default().scan(
                &self.text[..self.at],
                rest,
                self.previous,
                language,
                available,
            ),
        };
        let hole = matches!(scanned, Scan::HoleBrace);
        let (kind, len) = match scanned {
            Scan::Leaf(kind, len) => (kind, len),
            Scan::HoleBrace => (TokenKind::Punctuation, 1),
            Scan::Damage(cause, len) => {
                self.diagnostics
                    .push(cause.at(self.span(self.at, self.at + len)));
                (TokenKind::Damaged, len)
            }
            Scan::TooDeep(offset) => {
                return Some(self.refuse(Cause::NestingLimit, self.at + offset));
            }
        };
        if kind == TokenKind::Punctuation {
            let close = match &rest[..len] {
                "(" => Some(Closer::Char(')')),
                "[" => Some(Closer::Char(']')),
                "{" if hole => Some(Closer::Hole),
                "{" => Some(Closer::Char('}')),
                "⦃" => Some(Closer::Char('⦄')),
                _ => None,
            };
            if let Some(close) = close {
                if available == 0 {
                    return Some(self.refuse(Cause::NestingLimit, self.at));
                }
                self.closers.push(close);
            } else if self.closers.last().is_some_and(|closer| match closer {
                Closer::Char(c) => !hole && rest.starts_with(*c),
                Closer::Hole => hole && rest.starts_with('}'),
            }) {
                self.closers.pop();
            }
        }
        debug_assert!(len > 0);
        let span = self.span(self.at, self.at + len);
        self.previous = Some(kind);
        self.at += len;
        Some(Token { kind, span })
    }

    fn span(&self, start: usize, end: usize) -> Span {
        Span::checked(self.text, start, end)
            .expect("scanner must advance by complete UTF-8 characters")
    }

    fn refuse(&mut self, cause: Cause, at: usize) -> Token {
        self.diagnostics.push(cause.at(self.span(at, at)));
        let span = self.span(self.at, self.text.len());
        self.at = self.text.len();
        Token {
            kind: TokenKind::Unscanned,
            span,
        }
    }
}

// A plain } cannot release the budget held by an unfinished {! ... !}.
enum Closer {
    Char(char),
    Hole,
}

/// All lengths and offsets here are relative to the remaining text.
pub(crate) enum Scan {
    Leaf(TokenKind, usize),
    /// One visible brace in an AnTT hole marker.
    HoleBrace,
    Damage(Cause, usize),
    TooDeep(usize),
}

// LF ends the line in both scanners. Leave the entire CRLF for trivia so
// token, diagnostic and refusal boundaries remain usable by the editor.
fn before_newline(text: &str, lf: usize) -> usize {
    lf - usize::from(text.as_bytes()[..lf].ends_with(b"\r"))
}

#[inline]
pub(crate) fn line_comment(text: &str) -> Scan {
    let end = text
        .find('\n')
        .map_or(text.len(), |lf| before_newline(text, lf));
    Scan::Leaf(TokenKind::LineComment, end)
}

/// Both languages use two-byte ASCII markers. A marker consumes both bytes,
/// so the last byte of an opening marker cannot help close that comment.
pub(crate) fn block_comment(text: &str, open: &[u8; 2], close: &[u8; 2], limit: usize) -> Scan {
    let mut depth = 0;
    let mut i = 0;
    let bytes = text.as_bytes();
    while i + 1 < bytes.len() {
        let pair = &bytes[i..i + 2];
        if pair == open {
            if depth == limit {
                return Scan::TooDeep(i);
            }
            depth += 1;
            i += 2;
        } else if pair == close {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return Scan::Leaf(TokenKind::BlockComment, i);
            }
        } else {
            i += 1;
        }
    }
    Scan::Damage(Cause::UnterminatedComment, text.len())
}

/// `content` follows the prefix and opening quote. Escape validity belongs to a later pass.
pub(crate) fn quoted(text: &str, content: usize, kind: TokenKind, single_line: bool) -> Scan {
    let (closing, cause) = match kind {
        TokenKind::EscapedName => ('»', Cause::UnterminatedName),
        TokenKind::StringLiteral => ('"', Cause::UnterminatedString),
        TokenKind::Character | TokenKind::Byte => ('\'', Cause::UnterminatedCharacter),
        _ => unreachable!("only quoted tokens use this scanner"),
    };
    let mut escaped = false;
    for (offset, ch) in text[content..].char_indices() {
        if single_line && ch == '\n' {
            return Scan::Damage(cause, before_newline(text, content + offset));
        }
        if ch == closing && !escaped {
            return Scan::Leaf(kind, content + offset + ch.len_utf8());
        }
        escaped = !escaped && ch == '\\' && kind != TokenKind::EscapedName;
    }
    Scan::Damage(cause, text.len())
}
