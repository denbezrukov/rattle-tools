//! Surface AnTT pieces. Keep dots separate so later passes can select a member
//! without selecting its qualifier. The host uses a narrower byte-literal rule.

use crate::tokens::{Scan, block_comment, line_comment, quoted};
use crate::{Language, TokenKind, TokenKind::*};

pub(crate) fn scan(
    text: &str,
    previous: Option<(char, TokenKind)>,
    language: Language,
    nesting: usize,
) -> Scan {
    if text.starts_with("{-") {
        return block_comment(text, b"{-", b"-}", nesting);
    }
    // In the host, » ends a word only when it closed an escaped name.
    // A stray » leaves the scanner in a word, even if -- or b' follows.
    let gap = match previous {
        None => true,
        Some(('»', kind)) if language == Language::EmbeddedAntt => kind == EscapedName,
        Some((c, _)) => ends_word(c) && c != '«',
    };
    if gap && text.starts_with("--") {
        return line_comment(text);
    }
    if text.starts_with('"') {
        return quoted(text, 1, StringLiteral, true);
    }
    if text.starts_with('«') {
        return quoted(text, '«'.len_utf8(), EscapedName, true);
    }
    let can_start_byte = match previous {
        Some(('.', _)) => false,
        Some((c, _)) if language == Language::Antt && c.is_ascii_whitespace() => true,
        _ => gap,
    };
    if can_start_byte && let Some(len) = byte_len(text, language) {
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
        word if numeral(word) => Number,
        _ => Word,
    };
    Scan::Leaf(kind, end)
}

fn boundary(c: char) -> bool {
    c.is_ascii_whitespace() || ends_word(c)
}

// Tabs and CR are trivia but cannot introduce a line comment or a host byte.
fn ends_word(c: char) -> bool {
    " \n(){}⦃⦄.;,@\"«»".contains(c)
}

// AnTT also permits names beginning with digits, such as 3kg and 0≤n.
// Recognize the spelling without trying to fit its value in a machine integer.
fn numeral(word: &str) -> bool {
    let (radix, digits) = match word.as_bytes() {
        [b'0', b'x', ..] => (16, &word[2..]),
        [b'0', b'o', ..] => (8, &word[2..]),
        [b'0', b'b', ..] => (2, &word[2..]),
        [b'0'..=b'9', ..] => (10, word),
        _ => return false,
    };
    digits
        .split('_')
        .all(|group| !group.is_empty() && group.chars().all(|c| c.is_digit(radix)))
}

/// An incomplete b' is a name. In particular b'} leaves the closing brace
/// visible, while the complete literal b'}' shields it.
fn byte_len(text: &str, language: Language) -> Option<usize> {
    let tail = text.strip_prefix("b'")?;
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
        Some(c) if language == Language::Antt => boundary(c),
        Some(c) => ends_word(c),
        None => language == Language::Antt,
    };
    closed.then_some(len)
}
