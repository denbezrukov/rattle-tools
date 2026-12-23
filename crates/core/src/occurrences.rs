//! Locate direct references to the pair's AnTT namespace.
//!
//! The host cursor already records file-relative byte spans. Keep those
//! coordinates even for names spelled with escapes or operator holes.

use crate::{Language, Limits, RattleFile, Span, Token, TokenCursor, TokenKind, exports::unescape};

/// The written parts of a direct `specs.member` reference in a contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Site {
    /// Name of the declaration that owns this embedded region.
    pub owner: Span,
    pub qualifier: Span,
    pub dot: Span,
    /// Absent when the user has typed only the qualifier and a dot.
    pub member: Option<Span>,
    /// Empty range immediately after the dot, even before a closing brace.
    pub insertion: Span,
}

/// Return sites in source order. A different source revision or a damaged
/// region cannot provide reliable offsets. Resolution is a separate step.
pub fn collect_sites(text: &str, file: &RattleFile<'_>) -> Vec<Site> {
    let mut sites = Vec::new();
    if text != file.text() {
        return sites;
    }
    for region in file.regions().iter().filter(|r| !r.damaged) {
        let tokens = &file.tokens()[region.token_range()];
        let mut fields = Fields::default();
        let mut column = region.column as usize;
        let mut new_line = false;
        for (i, &token) in tokens.iter().enumerate() {
            let word = token.spelling(text);
            if !token.is_trivia() {
                if new_line {
                    fields.start_line(word, column);
                }
                let projected = continues_path(&tokens[..i], text);
                let right = &tokens[i + 1..];
                let dotted = right.first().is_some_and(|t| t.spelling(text) == ".");
                // Dots in a field list separate keywords too. Elsewhere,
                // a dot must have a segment on the right to qualify a word.
                let qualified = dotted && right.get(1).is_some_and(|&t| piece(t, text));
                let standalone = fields.active() || !(projected || qualified);
                fields.advance(word, standalone, column);
                if !fields.active()
                    && !projected
                    && dotted
                    && matches!(word, "specs" | "«specs»")
                    && let Some(site) = site(text, region.owner, token.span, right)
                {
                    sites.push(site);
                }
                new_line = false;
            }
            if let Some((_, tail)) = word.rsplit_once('\n') {
                column = tail.chars().count();
                new_line = true;
            } else {
                column += word.chars().count();
            }
        }
    }
    sites
}

// Inside `open M use ...` or `use { ... }` the dots separate fields.
// Indentation ends an unbraced list. Trivia moves the column but cannot
// consume a pending `use`, and the first line starts at the host column.
#[derive(Default)]
struct Fields {
    open: Option<usize>,
    mark: Option<usize>,
    listing: bool,
    after_use: bool,
    braces: usize,
}

impl Fields {
    fn active(&self) -> bool {
        self.listing || self.braces != 0
    }

    fn start_line(&mut self, word: &str, column: usize) {
        // Until the first use, a closing delimiter can line up with open.
        let closer = !self.listing && word.starts_with([')', '}', '⦄', ']', '!']);
        if self.braces == 0
            && self
                .open
                .is_some_and(|start| column < start || (column == start && !closer))
        {
            self.open = None;
            self.listing = false;
        }
    }

    fn advance(&mut self, word: &str, standalone: bool, column: usize) {
        let start = self.mark.take().unwrap_or(column);
        match word {
            "pub" | "abbrev" | "axiom" | "unfoldable" if standalone => self.mark = Some(start),
            "open" if standalone => {
                self.open = Some(start);
                self.listing = false;
            }
            "use" if standalone && self.open.is_some() => self.listing = true,
            "{" if self.after_use || self.active() => self.braces += 1,
            "}" => self.braces = self.braces.saturating_sub(1),
            _ => {}
        }
        self.after_use = standalone && word == "use";
    }
}

// Standalone operator and bracket tokens are still name characters
// when they touch an escape. The bang of a hole marker is separate.
fn piece(token: Token, text: &str) -> bool {
    token.is_name()
        || token.kind == TokenKind::Number
        || matches!(token.spelling(text), "[" | "]" | "=" | "|" | ":")
}

// Neither an invalid scalar nor an unpaired escape terminator is a
// safe point to split off a shorter name.
fn broken(token: Token, text: &str) -> bool {
    token.kind == TokenKind::Unknown || token.spelling(text) == "»"
}

fn joins_name(token: Token, text: &str) -> bool {
    piece(token, text) || broken(token, text) || token.spelling(text) == "."
}

fn continues_path(before: &[Token], text: &str) -> bool {
    match before {
        // Only a freestanding pair of dots is the AnTT rest marker.
        [left @ .., a, b] if a.spelling(text) == "." && b.spelling(text) == "." => {
            left.last().is_some_and(|&t| joins_name(t, text))
        }
        [.., last] => joins_name(*last, text),
        [] => false,
    }
}

fn site(text: &str, owner: Span, qualifier: Span, right: &[Token]) -> Option<Site> {
    let (dot, tail) = right.split_first()?;
    let dot = dot.span;
    let at = dot.end() as usize;
    let insertion = Span::checked(text, at, at).ok()?;
    let count = tail.iter().take_while(|&&t| piece(t, text)).count();
    let (parts, rest) = tail.split_at(count);
    if rest
        .first()
        .is_some_and(|&t| broken(t, text) || t.kind == TokenKind::Byte)
    {
        return None;
    }
    let member = if let Some(last) = parts.last() {
        if !valid_segment(text, parts) {
            return None;
        }
        // A binder dot before whitespace is separate from the name.
        // Never emit just the first two segments of a longer path.
        if let [dot, next, ..] = rest
            && dot.spelling(text) == "."
            && joins_name(*next, text)
        {
            return None;
        }
        Some(Span::checked(text, at, last.span.end() as usize).ok()?)
    } else {
        if rest
            .first()
            .is_some_and(|t| t.kind == TokenKind::LineComment || t.spelling(text) == ".")
        {
            return None;
        }
        None
    };
    Some(Site {
        owner,
        qualifier,
        dot,
        member,
        insertion,
    })
}

// The lossless lexer splits operator names around escaped atoms. An
// escape must be a whole atom, so only a hole may touch it on either side.
fn valid_segment(text: &str, parts: &[Token]) -> bool {
    let mut escaped = false;
    for (i, &token) in parts.iter().enumerate() {
        let word = token.spelling(text);
        if escaped && !word.starts_with('◌') {
            return false;
        }
        escaped = token.kind == TokenKind::EscapedName;
        if escaped {
            if (i > 0 && !parts[i - 1].spelling(text).ends_with('◌')) || !valid_escape(word) {
                return false;
            }
        } else if (parts.len() == 1 && word == "◌") || word.contains("◌◌") {
            return false;
        } else if token.kind == TokenKind::Number {
            // Surface numeral syntax is already checked by the lexer.
            // A positional field, unlike a standalone numeral, must fit in u32.
            let (base, digits) = match word.as_bytes() {
                [b'0', b'x', ..] => (16, &word[2..]),
                [b'0', b'o', ..] => (8, &word[2..]),
                [b'0', b'b', ..] => (2, &word[2..]),
                _ => (10, word),
            };
            return parts.len() == 1 && u32::from_str_radix(&digits.replace('_', ""), base).is_ok();
        }
    }
    true
}

fn valid_escape(written: &str) -> bool {
    let atom = unescape(written);
    if matches!(atom, "" | "_" | "deriving") || atom.starts_with('?') || atom.contains('◌') {
        return false;
    }
    // A letter prefix makes numeral and comment spellings ordinary name
    // characters while retaining the lexer's exact Unicode boundaries.
    let probe = format!("x{atom}");
    TokenCursor::new(
        &probe,
        Limits {
            max_tokens: 1,
            max_nesting: 0,
        },
    )
    .next_token(Language::Antt)
    .is_some_and(|t| t.kind == TokenKind::Word && t.span.end() as usize == probe.len())
}
