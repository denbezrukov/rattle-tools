use crate::{Span, Token, TokenKind};
use std::ops::Range;

/// The host grammar determines when these braces belong to AnTT.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegionKind {
    Requires,
    Ensures,
    Always,
    Canceled,
    PanicsOnlyIf,
    TotalIf,
    Spec,
    Ghost,
    For,
    Proof,
}

/// An embedded source range and its enclosing declaration, all in file coordinates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Region {
    pub kind: RegionKind,
    /// Name of the containing declaration, or the keyword of a ghost import.
    /// Closures and async blocks retain the enclosing function as owner.
    pub owner: Span,
    pub keyword: Span,
    pub name: Option<Span>,
    pub starred: bool,
    /// Excludes both braces. A damaged suffix can end at EOF.
    pub interior: Span,
    /// File byte offset of the physical line containing the opening brace.
    pub line_start: u32,
    /// Zero-based Unicode scalar column at the start of the interior.
    pub column: u32,
    /// Only undamaged regions can supply reference sites.
    pub damaged: bool,
    pub(crate) tokens: Range<usize>,
}

impl Region {
    /// Indices of guest leaves in the owning file's lossless token stream.
    pub fn token_range(&self) -> Range<usize> {
        self.tokens.clone()
    }
}

pub(crate) struct Introducer {
    pub kind: RegionKind,
    pub keyword: Span,
    pub name: Option<Span>,
    pub starred: bool,
}

impl Introducer {
    pub fn starts_clause(word: &str) -> bool {
        matches!(word, "ghost" | "for") || clause_word(word).is_some()
    }

    // Match only the tail of a signature. An optional name or star belongs
    // to the clause, never to the AnTT input.
    pub fn clause(text: &str, header: &[Token]) -> Option<Self> {
        let tail = header;
        let last = *tail.last()?;
        let word = last.spelling(text);
        if matches!(word, ":" | "=") {
            let [.., keyword, ident, _] = tail else {
                return None;
            };
            if keyword.spelling(text) == "ghost" && ident.is_name() {
                return Some(Self::new(
                    RegionKind::Ghost,
                    keyword.span,
                    Some(ident.span),
                    false,
                ));
            }
            return None;
        }
        if last.kind == TokenKind::StringLiteral {
            let [.., keyword, _] = tail else { return None };
            return (keyword.spelling(text) == "for")
                .then(|| Self::new(RegionKind::For, keyword.span, Some(last.span), false));
        }
        // Try the longer, named form first. A contextual word such as spec
        // is also a legal clause name. Fall back to the shorter form when
        // the earlier word is consumed by a return type or bound.
        let candidate = |header: &[Token], label| {
            let (mut keyword, mut before) = header.split_last()?;
            let starred = keyword.spelling(text) == "*";
            if starred {
                (keyword, before) = before.split_last()?;
            }
            let kind = clause_word(keyword.spelling(text))?;
            if expects_type(text, before) {
                return None;
            }
            Some(Self::new(kind, keyword.span, label, starred))
        };
        if last.is_name()
            && !matches!(word, "ensures" | "requires" | "ghost")
            && let Some(named) = candidate(&tail[..tail.len() - 1], Some(last.span))
        {
            return Some(named);
        }
        candidate(tail, None)
    }

    pub fn new(kind: RegionKind, keyword: Span, name: Option<Span>, starred: bool) -> Self {
        Self {
            kind,
            keyword,
            name,
            starred,
        }
    }
}

// A lifetime after & starts a reference. A lifetime in a bound such
// as impl Trait + 'a instead completes that bound.
fn reference_lifetime(text: &str, header: &[Token]) -> bool {
    matches!(header, [.., borrow, lifetime] if lifetime.kind == TokenKind::Lifetime
        && matches!(borrow.spelling(text), "&" | "&&"))
}

pub(crate) fn expects_type(text: &str, header: &[Token]) -> bool {
    let Some((last, rest)) = header.split_last() else {
        return false;
    };
    if last.kind == TokenKind::Lifetime {
        return reference_lifetime(text, header);
    }
    if last.spelling(text) == ">" {
        // A binder such as for<'a> still needs its trait path.
        let mut prefix = rest
            .iter()
            .rev()
            .skip_while(|t| t.kind == TokenKind::Lifetime || t.spelling(text) == ",");
        return prefix.next().is_some_and(|t| t.spelling(text) == "<")
            && prefix.next().is_some_and(|t| t.spelling(text) == "for");
    }
    matches!(
        last.spelling(text),
        "->" | "::"
            | ":"
            | "+"
            | "&"
            | "&&"
            | "?"
            | "*"
            | "mut"
            | "const"
            | "impl"
            | "dyn"
            | "as"
            | "where"
    )
}

fn clause_word(word: &str) -> Option<RegionKind> {
    Some(match word {
        "requires" => RegionKind::Requires,
        "ensures" => RegionKind::Ensures,
        "always" => RegionKind::Always,
        "canceled" => RegionKind::Canceled,
        "panics_only_if" => RegionKind::PanicsOnlyIf,
        "total_if" => RegionKind::TotalIf,
        "spec" => RegionKind::Spec,
        _ => return None,
    })
}

impl Token {
    pub(crate) fn spelling(self, text: &str) -> &str {
        &text[self.span.start() as usize..self.span.end() as usize]
    }

    pub(crate) fn is_name(self) -> bool {
        matches!(self.kind, TokenKind::Word | TokenKind::EscapedName)
    }

    pub(crate) fn is_trivia(self) -> bool {
        matches!(
            self.kind,
            TokenKind::Whitespace | TokenKind::LineComment | TokenKind::BlockComment
        )
    }
}
