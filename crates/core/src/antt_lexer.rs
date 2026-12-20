//! Surface AnTT pieces. Keep dots separate so later passes can select a member
//! without selecting its qualifier. The host uses a narrower byte-literal rule.

use crate::tokens::{Scan, block_comment, line_comment, quoted};
use crate::{Language, TokenKind::*};

pub(crate) fn scan(text: &str, previous: Option<char>, language: Language, nesting: usize) -> Scan {
    if text.starts_with("{-") {
        return block_comment(text, b"{-", b"-}", nesting);
    }
    if text.starts_with("--") && previous.is_none_or(|c| separates_word(c, language) && c != '«') {
        return line_comment(text);
    }
    if text.starts_with('"') {
        return quoted(text, 1, StringLiteral, true);
    }
    if text.starts_with('«') {
        return quoted(text, '«'.len_utf8(), EscapedName, true);
    }
    if let Some(len) = byte_len(text, previous, language) {
        return Scan::Leaf(Byte, len);
    }

    let first = text.chars().next().unwrap();
    if first.is_ascii_whitespace() {
        return Scan::Leaf(
            Whitespace,
            text.bytes().take_while(u8::is_ascii_whitespace).count(),
        );
    }
    if boundary(first) {
        return Scan::Leaf(Punctuation, first.len_utf8());
    }

    let end = text.find(boundary).unwrap_or(text.len());
    let kind = match &text[..end] {
        // Brackets can also be part of a name such as [[◌]].
        "[" | "]" | ":" | "=" | "|" => Punctuation,
        word if word.bytes().all(|b| b.is_ascii_digit()) => Number,
        _ => Word,
    };
    Scan::Leaf(kind, end)
}

fn boundary(c: char) -> bool {
    c.is_ascii_whitespace() || "(){}⦃⦄.;,@\"«»".contains(c)
}

// Keep tabs and CR in trivia, but mirror the host's narrower gap rule
// when deciding whether a comment or a byte can shield a brace.
fn separates_word(c: char, language: Language) -> bool {
    if c.is_ascii_whitespace() && language == Language::EmbeddedAntt {
        return matches!(c, ' ' | '\n');
    }
    boundary(c)
}

/// An incomplete b' is a name. In particular b'} leaves the closing brace
/// visible, while the complete literal b'}' shields it.
fn byte_len(text: &str, previous: Option<char>, language: Language) -> Option<usize> {
    let tail = text.strip_prefix("b'")?;
    if previous.is_some_and(|c| !separates_word(c, language) || matches!(c, '.' | '«')) {
        return None;
    }
    let len = match tail.as_bytes() {
        [b'\\', b'x', a, b, b'\'', ..]
            if language == Language::Antt && a.is_ascii_hexdigit() && b.is_ascii_hexdigit() =>
        {
            7
        }
        [
            b'\\',
            b'\\' | b'"' | b'\'' | b'n' | b'r' | b't' | b'0',
            b'\'',
            ..,
        ] => 5,
        [c @ b' '..=b'~', b'\'', ..] if !matches!(c, b'\\' | b'\'') => 4,
        _ => return None,
    };
    let closed = match text[len..].chars().next() {
        Some(c) => separates_word(c, language),
        None => language == Language::Antt,
    };
    closed.then_some(len)
}
