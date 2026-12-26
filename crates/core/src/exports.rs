use crate::antt::{Part, declarations};
use crate::{Diagnostic, DiagnosticCause as Cause, Limits, Span, TokenKind};
use crate::{Language, TokenCursor};

/// One public signature and the heads of its following equations.
/// Competing signatures deliberately have separate records.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Export {
    pub name: Span,
    pub equations: Vec<Span>,
}

/// File-relative locations in source order. The index never follows imports.
#[derive(Debug)]
pub struct SpecIndex {
    exports: Vec<Export>,
    diagnostics: Vec<Diagnostic>,
    complete: bool,
}

impl SpecIndex {
    pub fn exports(&self) -> &[Export] {
        &self.exports
    }
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
    /// Only a complete inventory can establish that a name is missing.
    /// A known signature can remain usable during an edit to its equation.
    pub fn is_complete(&self) -> bool {
        self.complete
    }
}

/// Index simple, explicit, public AnTT signatures. Check the framing of
/// their types and bodies without type checking or evaluating terms.
pub fn index_spec(text: &str, limits: Limits) -> SpecIndex {
    let mut index = SpecIndex {
        exports: Vec::new(),
        diagnostics: Vec::new(),
        complete: true,
    };
    // Only the current signature can own a clause. A failed parse
    // of the next declaration must still end that association.
    let mut active: Option<(&str, usize)> = None;
    let lex = declarations(text, limits, |parts, problem| {
        let previous = active.take();
        let damaged = parts.iter().any(|p| match p.kind {
            TokenKind::Damaged | TokenKind::Unknown => true,
            TokenKind::Punctuation => matches!(p.text, "@" | "»"),
            TokenKind::EscapedName => !is_name(*p),
            TokenKind::Word => invalid_holes(p.text),
            _ => false,
        });
        let malformed = problem.is_some();
        if let Some(issue) = problem {
            index.complete = false;
            index.diagnostics.push(issue);
        }
        let (marks, rest) = match modifiers(parts) {
            Ok(pair) => pair,
            Err(at) => return index.reject(Cause::InvalidDeclaration, at),
        };
        let Some((&name, tail)) = rest.split_first() else {
            return index.reject(Cause::InvalidDeclaration, parts[0].span);
        };
        let divider = tail.iter().position(|p| {
            p.depth == 0 && p.kind == TokenKind::Punctuation && matches!(p.text, ":" | "=")
        });
        let equation = divider.filter(|&i| tail[i].text == "=");
        let signature = divider.filter(|&i| tail[i].text == ":");
        let public = marks.iter().any(|p| p.text == "pub");

        // The surface language allows both unfolding directives and
        // operator fixity lines between a signature and its clauses.
        if marks.is_empty()
            && !malformed
            && !damaged
            && divider.is_none()
            && matches!(name.text, "infix" | "infixl" | "infixr" | "unfolding")
        {
            let valid = if name.text == "unfolding" {
                reference_count(tail).is_some()
            } else {
                matches!(tail, [level, names @ ..]
                    if level.kind == TokenKind::Number && !names.is_empty()
                        && names.iter().copied().all(is_name))
            };
            if valid {
                active = previous;
            } else {
                index.reject(Cause::InvalidDeclaration, name.span);
            }
            return;
        }

        // In `pub instances S = (a, b)`, S names a public set.
        // Match the whole header because a function can also be named
        // `instances`.
        if public
            && marks.len() == 1
            && name.text == "instances"
            && !malformed
            && !damaged
            && let [set, eq, members @ ..] = tail
            && eq.kind == TokenKind::Punctuation
            && eq.text == "="
            && is_name(*set)
            && instance_members(members)
        {
            return index.reject(Cause::UnsupportedExport, name.span);
        }

        let import = name.text == "from" && divider.is_none() || matches!(name.text, "use" | "mod");
        if import
            || matches!(
                name.text,
                "data"
                    | "record"
                    | "mutual"
                    | "module"
                    | "ruleset"
                    | "unfolding"
                    | "open"
                    | "infix"
                    | "infixl"
                    | "infixr"
            )
        {
            if public || rest.iter().any(|p| p.text == "pub") {
                index.reject(Cause::UnsupportedExport, name.span);
            } else if damaged || tail.is_empty() {
                index.reject(Cause::InvalidDeclaration, name.span);
            }
            return;
        }
        // A clause can begin with a parenthesized pattern. Leave mixfix
        // equations unattached. Their leftmost word is not a reliable head.
        if name.text == "("
            && marks.is_empty()
            && equation.is_some()
            && !tail.iter().any(|p| p.text == "pub")
        {
            return;
        }
        // A dot can introduce a longer path. A rejected character or
        // malformed numeral touching a name also makes its end unreliable.
        if !is_name(name)
            || tail.first().is_some_and(|p| {
                p.span.start() == name.span.end()
                    && (matches!(p.text, "." | "@" | "»")
                        || p.kind == TokenKind::Unknown
                        || (p.kind == TokenKind::Damaged && p.text.starts_with('«')))
            })
        {
            return index.reject(Cause::InvalidDeclaration, name.span);
        }
        if marks.is_empty()
            && let Some(i) = equation
        {
            if let Some((owner, id)) = previous
                && same_name(owner, name.text)
            {
                index.exports[id].equations.push(name.span);
                active = previous;
            }
            if tail.iter().any(|p| p.depth == 0 && p.text == "pub") {
                return index.reject(Cause::InvalidDeclaration, name.span);
            }
            if i + 1 == tail.len()
                || (damaged && !tail.iter().any(|p| p.kind == TokenKind::Damaged))
            {
                index
                    .diagnostics
                    .push(Cause::InvalidEquation.at(tail[i].span));
            }
            return;
        }

        let Some(i) = signature else {
            return index.reject(Cause::InvalidDeclaration, name.span);
        };
        if damaged || malformed || !levels(&tail[..i]) || !type_framed(&tail[i + 1..]) {
            return index.reject(Cause::InvalidDeclaration, name.span);
        }
        if public {
            if !marks.iter().any(|p| p.text == "axiom") {
                active = Some((name.text, index.exports.len()));
            }
            index.exports.push(Export {
                name: name.span,
                equations: Vec::new(),
            });
        }
    });
    if !lex.is_empty() {
        index.complete = false;
        index.diagnostics.extend(lex);
    }
    index
}

impl SpecIndex {
    fn reject(&mut self, cause: Cause, span: Span) {
        self.complete = false;
        self.diagnostics.push(cause.at(span));
    }
}

pub(crate) fn unescape(s: &str) -> &str {
    s.strip_prefix('«')
        .and_then(|s| s.strip_suffix('»'))
        .unwrap_or(s)
}

// Only escape delimiters disappear in the canonical spelling. Compare
// without copying a long signature for each of its equations.
fn same_name(a: &str, b: &str) -> bool {
    fn spelling(s: &str) -> impl Iterator<Item = char> {
        s.chars().filter(|&c| !matches!(c, '«' | '»'))
    }
    a == b || spelling(a).eq(spelling(b))
}

fn invalid_holes(s: &str) -> bool {
    s == "◌" || s.contains("◌◌")
}

fn valid_atom(atom: &str) -> bool {
    if !atom.contains(['«', '»']) {
        return true;
    }
    let word = unescape(atom);
    if word == atom || matches!(word, "" | "_" | "deriving") || word.starts_with('?') {
        return false;
    }
    // A leading ordinary letter lets escaped keywords, numerals and
    // comment markers use the lexer's exact word-boundary and Unicode
    // rules without interpreting the inner spelling as a standalone token.
    let probe = format!("x{word}");
    let mut cursor = TokenCursor::new(
        &probe,
        Limits {
            max_tokens: 1,
            max_nesting: 0,
        },
    );
    cursor
        .next_token(Language::Antt)
        .is_some_and(|t| t.kind == TokenKind::Word && t.span.end() as usize == probe.len())
}

fn is_name(p: Part<'_>) -> bool {
    if invalid_holes(p.text) {
        return false;
    }
    if p.kind == TokenKind::EscapedName {
        // Only a hole may touch an escaped atom on either side.
        return p.text.split('◌').all(valid_atom);
    }
    p.kind == TokenKind::Word
        && !p.text.starts_with('?')
        && !matches!(
            p.text,
            "data"
                | "record"
                | "where"
                | "module"
                | "mutual"
                | "deriving"
                | "package"
                | "use"
                | "mod"
                | "pub"
                | "unfoldable"
                | "abbrev"
                | "axiom"
                | "unfold"
                | "open"
                | "unfolding"
                | "ruleset"
                | "let"
                | "in"
                | "do"
                | "elim"
                | "as"
                | "infix"
                | "infixl"
                | "infixr"
                | "Type"
                | "𝕀"
                | "𝔽"
                | "coe"
                | "fcoe"
                | "tcoe"
                | "hcom"
                | "com"
                | "λ"
                | "→"
                | "×"
                | "↦"
                | "_"
        )
}

// An instance set names one reference or has one parenthesized body.
// Check the outer tuple separators. Leave the terms themselves opaque.
fn instance_members(parts: &[Part<'_>]) -> bool {
    if let [open, inside @ .., close] = parts
        && open.text == "("
        && close.text == ")"
    {
        if inside.iter().any(|p| p.depth == 0) {
            return false;
        }
        let mut fields = inside.split(|p| p.depth == 1 && p.text == ",").peekable();
        let mut count = 0;
        while let Some(field) = fields.next() {
            let Some(first) = field.first() else {
                // A trailing comma is legal only after two or more entries.
                return count >= 2 && fields.peek().is_none();
            };
            if first.text == "pub" && field.get(1).is_none_or(|p| p.text != ".") {
                return false;
            }
            count += 1;
        }
        true
    } else {
        reference_count(parts) == Some(1)
    }
}

// An unfolding line accepts one or more references. A set can name just
// one. In dotted names even a keyword or number can be a segment.
fn reference_count(mut parts: &[Part<'_>]) -> Option<usize> {
    let segment = |p: Part<'_>| {
        matches!(
            p.kind,
            TokenKind::Word | TokenKind::EscapedName | TokenKind::Number
        )
    };
    let mut count = 0;
    while let Some((&word, tail)) = parts.split_first() {
        count += 1;
        parts = tail;
        if !parts.first().is_some_and(|p| p.text == ".") {
            if !is_name(word) {
                return None;
            }
            continue;
        }
        // A numeral has no fraction. A.0.1 and 3.name are valid.
        if word.kind == TokenKind::Number
            && parts.get(1).is_some_and(|p| p.kind == TokenKind::Number)
        {
            return None;
        }
        let mut left = word;
        while let [dot, next, rest @ ..] = parts
            && dot.text == "."
        {
            if left.span.end() != dot.span.start()
                || dot.span.end() != next.span.start()
                || !segment(left)
                || !segment(*next)
                || next.text.starts_with("--")
                || (next.kind == TokenKind::Number && !fits_field_number(next.text))
            {
                return None;
            }
            left = *next;
            parts = rest;
        }
        if parts.first().is_some_and(|p| p.text == ".") {
            return None;
        }
    }
    (count != 0).then_some(count)
}

// The lexer accepts arbitrary-size numerals. A numbered projection in
// a qualified name is limited to u32 in AnTT. Check it without copying.
fn fits_field_number(text: &str) -> bool {
    let (radix, digits) = match text.as_bytes() {
        [b'0', b'x', ..] => (16, &text[2..]),
        [b'0', b'b', ..] => (2, &text[2..]),
        [b'0', b'o', ..] => (8, &text[2..]),
        _ => (10, text),
    };
    digits
        .chars()
        .filter(|&c| c != '_')
        .try_fold(0_u32, |n, ch| {
            n.checked_mul(radix)?.checked_add(ch.to_digit(radix)?)
        })
        .is_some()
}

// Both words can also be the name of a signature or an equation.
fn is_pattern_marker(tail: &[Part<'_>]) -> bool {
    let mut words = tail.iter().map(|p| p.text).peekable();
    words.next_if_eq(&"unfoldable");
    words.next() == Some("abbrev")
}

fn is_instance_marker(tail: &[Part<'_>]) -> bool {
    let Some((next, rest)) = tail.split_first() else {
        return false;
    };
    if matches!(next.text, "unfoldable" | "abbrev" | "axiom" | "pub") {
        return true;
    }
    is_name(*next)
        && rest
            .iter()
            .find(|p| p.depth == 0 && matches!(p.text, "=" | ":"))
            .is_some_and(|p| p.text == ":")
}

// A marker can only occur once, and axiom cannot mark a body.
fn modifiers<'a, 's>(parts: &'s [Part<'a>]) -> Result<(&'s [Part<'a>], &'s [Part<'a>]), Span> {
    let mut last = 0;
    for (i, p) in parts.iter().enumerate() {
        let rank = match p.text {
            "pattern" if i == 0 && is_pattern_marker(&parts[1..]) => 1,
            "instance" if i == 0 && is_instance_marker(&parts[1..]) => 1,
            "unfoldable" => 2,
            "abbrev" => 3,
            "axiom" => 4,
            "pub" => 5,
            _ => return Ok(parts.split_at(i)),
        };
        if rank <= last || (rank == 4 && last >= 2) {
            return Err(p.span);
        }
        last = rank;
    }
    Err(parts[0].span)
}

fn levels(parts: &[Part<'_>]) -> bool {
    if parts.is_empty() {
        return true;
    }
    let [open, inside @ .., close] = parts else {
        return false;
    };
    if open.text != "{"
        || close.text != "}"
        || inside.is_empty()
        || inside
            .iter()
            .any(|p| p.depth == 0 || matches!(p.text, ":" | "=" | "," | ";" | "{" | "}"))
    {
        return false;
    }
    let mut names = inside;
    while let Some((&p, rest)) = names.split_first() {
        if p.text == "(" {
            let Some(i) = rest.iter().position(|q| q.text == ")" && q.depth == 2) else {
                return false;
            };
            if i < 3 || !is_name(rest[0]) || rest[1].text != "≥" {
                return false;
            }
            names = &rest[i + 1..];
        } else if !is_name(p) || p.text == "≥" {
            return false;
        } else if rest.first().is_some_and(|q| q.text == "≥") {
            return names.len() == inside.len() && rest.len() > 1;
        } else {
            names = rest;
        }
    }
    true
}

fn type_framed(ty: &[Part<'_>]) -> bool {
    let Some(first) = ty.first() else {
        return false;
    };
    if matches!(first.text, "=" | ":" | "→" | "×" | "↦" | "," | ";" | "|") {
        return false;
    }
    // An annotated let at the top level of the term owns its colon
    // and equals sign. Bracketed binders never end the signature.
    let mut lets = 0usize;
    let mut bindings = 0usize;
    let mut prev = "";
    for p in ty.iter().filter(|p| p.depth == 0) {
        match p.text {
            "let" => lets += 1,
            ":" if lets == bindings => return false,
            "=" if lets > bindings => bindings += 1,
            "=" | "pub" => return false,
            "in" if bindings > 0 => {
                bindings -= 1;
                lets -= 1;
            }
            "→" | "×" | "↦" if matches!(prev, "→" | "×" | "↦") => return false,
            _ => {}
        }
        prev = p.text;
    }
    lets == 0
        && !matches!(
            prev,
            "=" | ":" | "→" | "×" | "↦" | "," | ";" | "|" | "." | "λ" | "in"
        )
}
