//! Top-level layout for the surface AnTT signature inventory. Nested blocks
//! remain part of the surrounding declaration, never independent file exports.

use crate::{Diagnostic, DiagnosticCause as Cause, Language, Limits, Span, TokenCursor, TokenKind};

#[derive(Clone, Copy)]
pub(super) struct Part<'a> {
    pub text: &'a str,
    pub kind: TokenKind,
    pub span: Span,
    pub depth: usize,
}

impl Part<'_> {
    // A byte literal ends before an escape. In the other direction the
    // initial 'b' would touch the escape, making the entire segment invalid.
    fn joins_escape(self, right: Self) -> bool {
        self.span.end() == right.span.start()
            && self.name_piece()
            && (right.kind == TokenKind::EscapedName
                || (self.text.ends_with('»')
                    && (right.name_piece() || right.kind == TokenKind::Byte)))
    }

    fn name_piece(self) -> bool {
        matches!(
            self.kind,
            TokenKind::Word | TokenKind::EscapedName | TokenKind::Number
        ) || matches!(self.text, "[" | "]" | ":" | "=" | "|")
    }
}

// AnTT has names made of symbols. Only freestanding delimiters participate
// in layout. M.] and an escaped name are both ordinary name segments.
fn closer(part: Part<'_>) -> Option<&'static str> {
    if part.kind != TokenKind::Punctuation {
        return None;
    }
    match part.text {
        "(" => Some(")"),
        "[" => Some("]"),
        "{" => Some("}"),
        "⦃" => Some("⦄"),
        _ => None,
    }
}

#[derive(Default)]
struct Declaration<'a> {
    parts: Vec<Part<'a>>,
    groups: Vec<(&'static str, Span)>,
    problem: Option<Diagnostic>,
}

impl<'a> Declaration<'a> {
    fn finish(&mut self, emit: &mut impl FnMut(&[Part<'a>], Option<Diagnostic>)) {
        if let Some(&(_, open)) = self.groups.first() {
            self.problem
                .get_or_insert_with(|| Cause::InvalidDelimiter.at(open));
        }
        if !self.parts.is_empty() {
            emit(&self.parts, self.problem.take());
            self.parts.clear();
        }
    }

    fn push(&mut self, text: &'a str, part: Part<'a>) {
        // The lossless lexer splits around each escaped atom. Keep the
        // entire touching run for validation, even in a malformed name
        // such as `pub«x»`. Trivia and dots always end the segment.
        if let Some(left) = self.parts.last_mut()
            && left.joins_escape(part)
        {
            let start = left.span.start() as usize;
            let end = part.span.end() as usize;
            left.span = Span::checked(text, start, end).expect("adjacent token boundaries");
            left.text = &text[start..end];
            left.kind = TokenKind::EscapedName;
            return;
        }

        // The lexer splits {! and !} so every brace still has its own span.
        if part.kind == TokenKind::Punctuation
            && part.text == "!"
            && let Some((end, open)) = self.groups.last_mut()
            && *end == "}"
            && open.end() == part.span.start()
        {
            *end = "!}";
        } else if let Some(end) = closer(part) {
            self.groups.push((end, part.span));
        } else if part.kind == TokenKind::Punctuation && matches!(part.text, ")" | "]" | "}" | "⦄")
        {
            let marker = self.parts.last().is_some_and(|p| {
                p.text == "!"
                    && p.kind == TokenKind::Punctuation
                    && p.span.end() == part.span.start()
            });
            if self.groups.last().is_some_and(|(end, open)| {
                if part.text == "}" && marker && part.span.start() > open.end() + 1 {
                    *end == "!}"
                } else {
                    *end == part.text
                }
            }) {
                self.groups.pop();
            } else {
                self.problem
                    .get_or_insert_with(|| Cause::InvalidDelimiter.at(part.span));
            }
        }
        self.parts.push(part);
    }
}

/// Read the first token's column once. Subsequent lines at that column
/// start declarations only outside brackets. Do not restart at a line
/// inside an unfinished group. It could contain a nested declaration.
pub(super) fn declarations<'a>(
    text: &'a str,
    limits: Limits,
    mut emit: impl FnMut(&[Part<'a>], Option<Diagnostic>),
) -> Vec<Diagnostic> {
    let mut cursor = TokenCursor::new(text, limits);
    let mut current = Declaration::default();
    let mut margin = None;
    let mut column = 0;
    let mut line_head = true;
    while let Some(t) = cursor.next_token(Language::Antt) {
        if t.kind == TokenKind::Eof {
            break;
        }
        if t.kind == TokenKind::Unscanned {
            // A refusal is not an implicit end of the current declaration.
            // Retain a previous line only at a known item boundary.
            if line_head && current.groups.is_empty() && margin.is_some_and(|base| column <= base) {
                current.finish(&mut emit);
            }
            return cursor.diagnostics().to_vec();
        }
        let s = &text[t.span.start() as usize..t.span.end() as usize];
        if !matches!(
            t.kind,
            TokenKind::Whitespace | TokenKind::LineComment | TokenKind::BlockComment
        ) {
            let base = *margin.get_or_insert(column);
            if line_head && column <= base {
                if current.groups.is_empty() {
                    current.finish(&mut emit);
                }
                if column < base
                    || current.groups.last().is_some_and(|(end, _)| {
                        t.kind != TokenKind::Punctuation
                            || (*end != s && !(*end == "!}" && s == "!"))
                    })
                {
                    current
                        .problem
                        .get_or_insert_with(|| Cause::InvalidLayout.at(t.span));
                }
            }
            line_head = false;
            current.push(
                text,
                Part {
                    text: s,
                    kind: t.kind,
                    span: t.span,
                    depth: current.groups.len(),
                },
            );
        }
        if let Some(i) = s.rfind(['\n', '\r']) {
            line_head = true;
            column = s[i + 1..].chars().count();
        } else {
            column += s.chars().count();
        }
    }
    current.finish(&mut emit);
    cursor.diagnostics().to_vec()
}
