//! Local recovery within the function boundaries established by the host parser.

use crate::{
    Diagnostic, DiagnosticCause as Cause, ItemKind, Limits, RattleFile, Span, Token, TokenKind,
};
use std::ops::Range;

/// Check delimiters and empty argument slots in Rattle function bodies.
///
/// Returns additional diagnostics in source order. Keep the diagnostics from
/// [`crate::parse_rattle`] too, including any refusal or incomplete framing.
/// This pass does not validate arbitrary expressions, types or macro contents.
/// The token budget covers the file. The nesting budget bounds the work stack
/// inside each outermost function, including its braces and nested functions.
pub fn check_bodies(text: &str, file: &RattleFile<'_>, limits: Limits) -> Vec<Diagnostic> {
    if text != file.text() {
        return vec![Cause::BodySourceMismatch.at(Span::checked(text, 0, 0).unwrap())];
    }
    let tokens = file.tokens();
    if let Some(t) = tokens.get(limits.max_tokens)
        && !matches!(t.kind, TokenKind::Eof | TokenKind::Unscanned)
    {
        let at = t.span.start() as usize;
        return vec![Cause::TokenLimit.at(Span::checked(text, at, at).unwrap())];
    }

    // Only the outermost complete bodies need jobs. At a nested item,
    // jump across its signature and enter its block on the same work stack.
    // Thus even a chain of local functions never revisits its inner bodies.
    let index = |at| tokens.partition_point(|t| t.span.start() < at);
    let mut jobs: Vec<Range<usize>> = Vec::new();
    let mut jump = vec![0; tokens.len()];
    for item in file.items() {
        let Some(body) = item.body else { continue };
        let open = index(body.start());
        if jobs.last().is_some_and(|job| open < job.end) {
            jump[index(item.keyword.start())] = open;
        } else if item.kind == ItemKind::Function {
            jobs.push(open..index(body.end()));
        }
    }
    // A group occupies one expression slot. Skip both delimiters as well
    // as all the leaves inside, even if they look like ordinary calls.
    for group in file.macro_groups() {
        jump[group.start] = group.end;
    }
    for region in file.regions() {
        let interior = region.token_range();
        jump[interior.start - 1] = interior.end + 1;
    }

    let mut found = Vec::new();
    let mut stack = Vec::new();
    for job in jobs {
        stack.clear();
        if let Err(span) = check(
            text,
            tokens,
            &jump,
            job,
            limits.max_nesting,
            &mut stack,
            &mut found,
        ) {
            found.push(Cause::NestingLimit.at(span));
            break;
        }
    }
    found
}

struct Frame {
    closer: &'static str,
    call: bool,
    attribute: bool,
    angles: usize,
}

fn check(
    text: &str,
    tokens: &[Token],
    jump: &[usize],
    job: Range<usize>,
    limit: usize,
    stack: &mut Vec<Frame>,
    found: &mut Vec<Diagnostic>,
) -> Result<(), Span> {
    let mut at = job.start;
    let mut previous = "";
    let mut callee = false;
    while at < job.end {
        let token = tokens[at];
        let word = token.spelling(text);
        if jump[at] > at {
            // A macro result can itself be called, as in factory!()(x).
            callee = matches!(word, "{" | "[" | "(");
            previous = "";
            at = jump[at];
            continue;
        }
        at += 1;
        if token.is_trivia() {
            continue;
        }
        let mut value = ends_value(token, word) && previous != "fn";
        match word {
            "(" | "[" | "{" => {
                if stack.len() == limit {
                    return Err(token.span);
                }
                // Hints such as #[allow(...)] contain tool-specific tokens.
                // Keep their delimiters but never infer calls inside them.
                let attribute = (word == "[" && matches!(previous, "#" | "#!"))
                    || stack.last().is_some_and(|parent| parent.attribute);
                stack.push(Frame {
                    closer: match word {
                        "(" => ")",
                        "[" => "]",
                        _ => "}",
                    },
                    call: word == "(" && callee && !attribute,
                    attribute,
                    angles: 0,
                });
            }
            "}" => {
                // A missing ')' or ']' cannot eat a block boundary. The
                // structural pass already diagnoses unmatched openers here.
                while let Some(frame) = stack.pop() {
                    if frame.closer == "}" {
                        break;
                    }
                }
            }
            ")" | "]" => {
                if let Some(closed) = stack.pop_if(|frame| frame.closer == word) {
                    value = !closed.attribute;
                } else {
                    found.push(Cause::UnbalancedGroup.at(token.span));
                }
            }
            "," if matches!(previous, "(" | ",")
                && stack
                    .last()
                    .is_some_and(|frame| frame.call && frame.angles == 0) =>
            {
                found.push(Cause::ExpectedExpression.at(token.span));
            }
            // Only explicit type arguments can turn a closing angle into
            // a callee. A comparison or shift followed by a tuple cannot.
            "<" | "<<"
                if let Some(frame) = stack.last_mut()
                    && (previous == "::" || frame.angles != 0) =>
            {
                frame.angles += word.len();
            }
            ">" | ">>" | ">=" | ">>=" if let Some(frame) = stack.last_mut() => {
                // In `f::<T>==x` the lexer joins the closing angle to
                // the first '='. Consume the angle but keep the operator.
                let angles = word.trim_end_matches('=').len();
                value = frame.angles == angles && !word.ends_with('=');
                frame.angles = frame.angles.saturating_sub(angles);
            }
            _ => {}
        }
        previous = if previous == "#" && word == "!" {
            "#!"
        } else {
            word
        };
        callee = value;
    }
    Ok(())
}

fn ends_value(token: Token, word: &str) -> bool {
    match token.kind {
        TokenKind::Word => !matches!(
            word,
            "as" | "break"
                | "const"
                | "else"
                | "fn"
                | "for"
                | "if"
                | "in"
                | "let"
                | "match"
                | "mut"
                | "ref"
                | "return"
                | "while"
                | "yield"
        ),
        TokenKind::Punctuation => matches!(word, ")" | "]" | "}" | "?"),
        TokenKind::EscapedName
        | TokenKind::Number
        | TokenKind::StringLiteral
        | TokenKind::Character
        | TokenKind::Byte => true,
        _ => false,
    }
}
