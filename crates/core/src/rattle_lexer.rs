//! Ordinary Rattle tokens. The host can also start a raw string inside a
//! word when skipping a body, so that scan needs its own framing rules.

use crate::tokens::{Scan, block_comment, line_comment, quoted};
use crate::{DiagnosticCause as Cause, TokenKind::*};

#[inline]
pub(crate) fn scan(text: &str, nesting: usize) -> Scan {
    let bytes = text.as_bytes();
    match bytes {
        [b'/', b'/', ..] => line_comment(text),
        [b'/', b'*', ..] => block_comment(text, b"/*", b"*/", nesting),
        [b'"', ..] => quoted(text, 1, StringLiteral, false),
        [b'b' | b'c', b'"', ..] => quoted(text, 2, StringLiteral, false),
        [b'\'', ..] => apostrophe(text, 1),
        [b'b', b'\'', ..] => apostrophe(text, 2),
        [b'0'..=b'9', ..] => Scan::Leaf(Number, number_len(bytes)),
        [first, ..] if space(*first) => {
            Scan::Leaf(Whitespace, bytes.iter().take_while(|&&b| space(b)).count())
        }
        [first, ..] if word(*first) => {
            if let Some(raw) = raw_string(text) {
                return raw;
            }
            if let Some(after) = text.strip_prefix("r#") {
                let len = word_len(after.as_bytes());
                if raw_keyword(&after[..len]) {
                    return Scan::Leaf(EscapedName, 2 + len);
                }
            }
            Scan::Leaf(Word, word_len(bytes))
        }
        _ => punctuation(bytes),
    }
}

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n' | 0x0c)
}

fn word_len(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|&&b| word(b)).count()
}

// Only keywords that can be escaped in Rattle form a single r# name.
fn raw_keyword(word: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "do",
        "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in",
        "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
        "return", "static", "struct", "trait", "true", "try", "type", "typeof", "unsafe",
        "unsized", "use", "virtual", "where", "while", "yield",
    ];
    KEYWORDS.contains(&word)
}

fn number_len(bytes: &[u8]) -> usize {
    let digits = |s: &[u8]| {
        s.iter()
            .take_while(|&&b| b.is_ascii_digit() || b == b'_')
            .count()
    };
    let mut end = digits(bytes);
    // A range or a field access leaves the dot for the next scan.
    if bytes.get(end) == Some(&b'.') {
        match bytes.get(end + 1) {
            Some(b'0'..=b'9') => end += 1 + digits(&bytes[end + 1..]),
            Some(b) if *b == b'.' || word(*b) => return end,
            _ => return end + 1,
        }
    }
    if matches!(bytes[end..], [b'e' | b'E', b'+' | b'-', ..]) {
        end += 2;
    }
    end + word_len(&bytes[end..])
}

fn apostrophe(text: &str, content: usize) -> Scan {
    let tail = &text[content..];
    if let Some(first) = tail.chars().next() {
        if first == '\\' || tail[first.len_utf8()..].starts_with('\'') {
            let kind = if content == 2 { Byte } else { Character };
            return quoted(text, content, kind, false);
        }
        if word(tail.as_bytes()[0]) {
            // In b'a, the b is a separate name followed by the lifetime 'a.
            return if content == 2 {
                Scan::Leaf(Word, 1)
            } else {
                Scan::Leaf(Lifetime, 1 + word_len(tail.as_bytes()))
            };
        }
    }
    Scan::Damage(Cause::UnterminatedCharacter, content)
}

fn raw_string(text: &str) -> Option<Scan> {
    let tail = match text.as_bytes() {
        [b'r', ..] => &text[1..],
        [b'b' | b'c', b'r', ..] => &text[2..],
        _ => return None,
    };
    let body = tail.trim_start_matches('#');
    let hashes = &tail[..tail.len() - body.len()];
    let body = body.strip_prefix('"')?;
    for (offset, _) in body.match_indices('"') {
        if body[offset + 1..].starts_with(hashes) {
            let len = text.len() - body.len() + offset + 1 + hashes.len();
            return Some(Scan::Leaf(StringLiteral, len));
        }
    }
    Some(Scan::Damage(Cause::UnterminatedString, text.len()))
}

fn punctuation(bytes: &[u8]) -> Scan {
    let len = match bytes {
        [b'<', b'<', b'=', ..] | [b'>', b'>', b'=', ..] | [b'.', b'.', b'=', ..] => 3,
        [b'-' | b'=', b'>', ..] => 2,
        [a, b, ..] if a == b && matches!(a, b'<' | b'>' | b'&' | b'|' | b':' | b'.') => 2,
        [
            b'<' | b'>' | b'=' | b'!' | b'+' | b'-' | b'*' | b'/' | b'%' | b'&' | b'|' | b'^',
            rest @ ..,
        ] => 1 + usize::from(rest.starts_with(b"=")),
        [
            b'(' | b')' | b'[' | b']' | b'{' | b'}' | b',' | b':' | b';' | b'.' | b'?' | b'#'
            | b'@',
            ..,
        ] => 1,
        // Keep unknown ASCII single. The host charges one token per maximal
        // non-ASCII run, which necessarily ends at a UTF-8 boundary.
        _ => {
            let wide = bytes.iter().take_while(|b| !b.is_ascii()).count();
            return Scan::Leaf(Unknown, wide.max(1));
        }
    };
    Scan::Leaf(Punctuation, len)
}
