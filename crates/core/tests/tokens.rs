use Language::{Antt, EmbeddedAntt, Rattle};
use TokenKind::*;
use rattle_tools_core::{
    DiagnosticCause as Cause, Language, Lexed, Limits, Severity, Span, Token, TokenCursor,
    TokenKind, lex,
};

const CALLER: &str = include_str!("../../../fixtures/m1/a/src/lib.rt");
const PROVIDER: &str = include_str!("../../../fixtures/m1/a/specs/Lib.antt");

fn slice(text: &str, span: Span) -> &str {
    &text[span.start() as usize..span.end() as usize]
}

fn assert_lossless(text: &str, tokens: &[Token]) {
    let mut rebuilt = std::string::String::new();
    for token in tokens {
        assert_eq!(token.span.start() as usize, rebuilt.len());
        let part = slice(text, token.span);
        assert_eq!(part.is_empty(), token.kind == Eof);
        rebuilt.push_str(part);
    }
    assert_eq!(rebuilt, text);
    assert_eq!(tokens.last().unwrap().kind, Eof);
    assert_eq!(tokens.iter().filter(|t| t.kind == Eof).count(), 1);
}

fn scan(language: Language, text: &str) -> Lexed {
    let output = lex(language, text, Limits::default());
    assert_lossless(text, &output.tokens);
    for diagnostic in &output.diagnostics {
        slice(text, diagnostic.span);
    }
    output
}

#[test]
fn lossless_tokens() {
    for (language, text) in [
        (Rattle, CALLER),
        (Antt, PROVIDER),
        (Rattle, ""),
        (Antt, ""),
        (Rattle, "\t /* outer /* inner */ */\r\n\t"),
        (Antt, " {- α {- β -} -}\n\t"),
        (Rattle, "fn x() {}\t\t"),
        (Antt, "«name»\t\t"),
    ] {
        let output = scan(language, text);
        assert_eq!(output.diagnostics, []);
    }

    for (language, comment) in [(Rattle, "// final 🦀"), (Antt, "-- final 🦀")] {
        let text = format!("x \n{comment}");
        let output = scan(language, &text);
        let last = &output.tokens[output.tokens.len() - 2];
        assert_eq!(last.kind, LineComment);
        assert_eq!(slice(&text, last.span), comment);
    }
}

#[test]
fn damaged_suffix() {
    for (language, tail, cause) in [
        (Rattle, "/* outer /* nested */", Cause::UnterminatedComment),
        (Antt, "{- outer {- nested -}", Cause::UnterminatedComment),
        (Rattle, "r##\"unclosed\"#", Cause::UnterminatedString),
        (Rattle, "b\"escaped\\\"", Cause::UnterminatedString),
        (Rattle, "b'\\", Cause::UnterminatedCharacter),
        (Antt, "\"unclosed\\", Cause::UnterminatedString),
        (EmbeddedAntt, "«unfinished", Cause::UnterminatedName),
    ] {
        let text = format!("ok {tail}");
        let output = scan(language, &text);
        assert_eq!(output.tokens[0].kind, Word);
        let damaged = &output.tokens[2];
        assert_eq!(damaged.kind, Damaged);
        assert_eq!(slice(&text, damaged.span), tail);
        let [diagnostic] = output.diagnostics.as_slice() else {
            panic!("expected one diagnostic for {text:?}");
        };
        assert_eq!(diagnostic.cause, cause);
        assert_eq!(diagnostic.severity, Severity::Error);
        assert!(diagnostic.code.starts_with("syntax."));
        assert!(!diagnostic.message.is_empty());
        assert_eq!(diagnostic.span, damaged.span);
    }

    for tail in ["«cut", "\"cut", "\"cut\\"] {
        let text = format!("{tail}\nnext");
        let output = scan(Antt, &text);
        assert_eq!(slice(&text, output.diagnostics[0].span), tail);
        assert_eq!(output.tokens[2].kind, Word);
        assert_eq!(slice(&text, output.tokens[2].span), "next");
    }
}

fn pieces(language: Language, text: &str) -> Vec<(TokenKind, &str)> {
    let output = scan(language, text);
    assert_eq!(output.diagnostics, [], "{text:?}");
    output
        .tokens
        .iter()
        .filter(|t| !matches!(t.kind, Whitespace | Eof))
        .map(|t| (t.kind, slice(text, t.span)))
        .collect()
}

#[test]
fn rattle_boundaries() {
    for (text, kind) in [
        ("r#type", EscapedName),
        ("'a", Lifetime),
        ("'≡'", Character),
        (r"'\''", Character),
        ("b'}'", Byte),
        (r#"b"/* } */""#, StringLiteral),
        ("\"a\nb\"", StringLiteral),
        (r###"r##"x"# } "##"###, StringLiteral),
        (r##"br#"" // "#"##, StringLiteral),
        (r#"cr"}""#, StringLiteral),
        ("/* } /* quoted */ { */", BlockComment),
        ("1.2e-3f32", Number),
    ] {
        assert_eq!(pieces(Rattle, text), [(kind, text)]);
    }
    assert_eq!(
        pieces(Rattle, "b'a> 1..=2 x::f"),
        [
            (Word, "b"),
            (Lifetime, "'a"),
            (Punctuation, ">"),
            (Number, "1"),
            (Punctuation, "..="),
            (Number, "2"),
            (Word, "x"),
            (Punctuation, "::"),
            (Word, "f")
        ]
    );
}

#[test]
fn antt_words_and_bytes() {
    for text in ["get_elem?", "◌≈◌", "[[◌]]", "x'", "a--b", "x=y", "T-Score"] {
        assert_eq!(pieces(Antt, text), [(Word, text)]);
    }
    for language in [Antt, EmbeddedAntt] {
        assert_eq!(
            pieces(language, "specs.«in»{- {- } -} -}--tail"),
            [
                (Word, "specs"),
                (Punctuation, "."),
                (EscapedName, "«in»"),
                (BlockComment, "{- {- } -} -}"),
                (LineComment, "--tail")
            ]
        );
        assert_eq!(
            pieces(language, "b'}' b'\\n' b'}"),
            [
                (Byte, "b'}'"),
                (Byte, "b'\\n'"),
                (Word, "b'"),
                (Punctuation, "}")
            ]
        );
        assert_eq!(
            pieces(language, "x.b'a' b'a'z"),
            [
                (Word, "x"),
                (Punctuation, "."),
                (Word, "b'a'"),
                (Word, "b'a'z")
            ]
        );
    }
    assert_eq!(pieces(Antt, r"b'\xFF'"), [(Byte, r"b'\xFF'")]);
    assert_eq!(pieces(EmbeddedAntt, r"b'\xFF' "), [(Word, r"b'\xFF'")]);
}

#[test]
fn antt_numerals_and_digit_names() {
    for language in [Antt, EmbeddedAntt] {
        for text in ["31", "1_000", "0x1f", "0xA_F", "0o37", "0b1_1111"] {
            assert_eq!(pieces(language, text), [(Number, text)]);
        }
        for text in ["3kg", "0≤n", "0b1→x", "_1"] {
            assert_eq!(pieces(language, text), [(Word, text)]);
        }
        assert_eq!(pieces(language, "«31»"), [(EscapedName, "«31»")]);
    }
}

#[test]
fn antt_comment_separators() {
    for language in [Antt, EmbeddedAntt] {
        for prefix in ["\t", "\r", "x", " \t"] {
            let text = format!("{prefix}-- }}");
            assert!(pieces(language, &text).contains(&(Punctuation, "}")));
        }
        for prefix in ["", " ", "\r\n", "."] {
            let text = format!("{prefix}-- }}");
            assert!(pieces(language, &text).contains(&(LineComment, "-- }")));
        }
    }
}

#[test]
fn embedded_word_boundaries() {
    // The host treats a tab as part of a word when looking for a closing brace.
    // A following dash pair or byte prefix cannot hide the closing brace.
    for text in ["\t-- }", "\tb'}' ", "x.b'}' ", "b'}'suffix", "b'}"] {
        let tokens = pieces(EmbeddedAntt, text);
        assert!(
            tokens.contains(&(Punctuation, "}")),
            "{text:?} produced {tokens:?}"
        );
    }
    for text in ["..-- }", "«}»", "b'}' ", "b'\\\"' -- }", "\"} --\""] {
        assert!(
            !pieces(EmbeddedAntt, text).contains(&(Punctuation, "}")),
            "{text:?}"
        );
    }
}

#[test]
fn embedded_name_closers() {
    // Removing « must not let a stray » hide the end of the host clause.
    for (text, expected) in [
        ("fn f() ensures {»-- } {}", 21),
        ("fn f() ensures {»b'}' } {}", 20),
        ("fn f() ensures {\n«in»-- }\n} {}", 28),
        ("fn f() ensures {«in»b'}' } {}", 27),
        ("fn f() ensures {«in»»-- } {}", 27),
        ("fn f() ensures {«in»»b'}' } {}", 26),
    ] {
        let mut cursor = TokenCursor::new(text, Limits::default());
        let mut mode = Rattle;
        let mut close = None;
        while let Some(token) = cursor.next_token(mode) {
            if token.kind == Punctuation {
                match slice(text, token.span) {
                    "{" => mode = EmbeddedAntt,
                    "}" => {
                        close = Some(token.span.start());
                        break;
                    }
                    _ => {}
                }
            }
        }
        assert_eq!(close, Some(expected), "{text:?}");
        assert!(cursor.diagnostics().is_empty());
    }

    // The standalone rule checks the preceding character alone.
    assert_eq!(
        pieces(Antt, "»-- }"),
        [(Punctuation, "»"), (LineComment, "-- }")]
    );
}

#[test]
fn every_prefix_is_lossless() {
    for (language, text) in [
        (Rattle, CALLER),
        (Antt, PROVIDER),
        (Rattle, "/*🦀*/ 'λ' br##\"}\"## //尾"),
        (EmbeddedAntt, "«α» b'\\n' {- \" -} ⦃🦀⦄"),
    ] {
        for (end, _) in text.char_indices() {
            scan(language, &text[..end]);
        }
        scan(language, text);
    }
}

#[test]
fn mode_changes_follow_the_parser() {
    let text = "spec { «}» b'}' \"}\" {- } -} -- }\n } // tail";
    let mut cursor = TokenCursor::new(text, Limits::default());
    let mut mode = Rattle;
    let mut tokens = Vec::new();
    while let Some(token) = cursor.next_token(mode) {
        if token.kind == Punctuation {
            match slice(text, token.span) {
                "{" => mode = EmbeddedAntt,
                "}" => mode = Rattle,
                _ => panic!("unexpected punctuation"),
            }
        }
        tokens.push(token);
    }
    assert_lossless(text, &tokens);
    assert!(cursor.diagnostics().is_empty());
    assert_eq!(tokens.iter().filter(|t| t.kind == Punctuation).count(), 2);
    let comments: Vec<_> = tokens
        .iter()
        .filter(|t| t.kind == LineComment)
        .map(|t| slice(text, t.span))
        .collect();
    assert_eq!(comments, ["-- }", "// tail"]);
    assert_eq!(
        pieces(Rattle, "spec { -- }").last(),
        Some(&(Punctuation, "}"))
    );
}

#[test]
fn independent_limits() {
    for (language, text, tokens, depth, cause) in [
        (Rattle, "abc", 0, 10, Cause::TokenLimit),
        (Antt, "x -- end", 2, 10, Cause::TokenLimit),
        (Rattle, "((x))", 100, 1, Cause::NestingLimit),
        (Antt, "⦃⦃x⦄⦄", 100, 1, Cause::NestingLimit),
        (Rattle, "/* /* */ */", 100, 1, Cause::NestingLimit),
        (Antt, "{- {- -} -}", 100, 1, Cause::NestingLimit),
    ] {
        let limits = Limits {
            max_tokens: tokens,
            max_nesting: depth,
        };
        let output = lex(language, text, limits);
        assert_lossless(text, &output.tokens);
        assert!(output.tokens.len() <= tokens + 2);
        assert_eq!(output.tokens[output.tokens.len() - 2].kind, Unscanned);
        assert_eq!(output.diagnostics.len(), 1);
        assert_eq!(output.diagnostics[0].code, "resource.limit");
        assert_eq!(output.diagnostics[0].cause, cause);
    }
    let exact = Limits {
        max_tokens: 2,
        max_nesting: 1,
    };
    assert!(lex(Rattle, "()", exact).diagnostics.is_empty());
    let mut cursor = TokenCursor::new("{ X }", exact);
    assert_eq!(cursor.next_token(Rattle).unwrap().kind, Punctuation);
    assert_eq!(cursor.next_token(EmbeddedAntt).unwrap().kind, Whitespace);
    assert_eq!(cursor.next_token(EmbeddedAntt).unwrap().kind, Unscanned);
    assert_eq!(cursor.next_token(Rattle).unwrap().kind, Eof);
    assert!(cursor.next_token(Rattle).is_none());
    assert_eq!(cursor.diagnostics()[0].cause, Cause::TokenLimit);
}

#[test]
fn deep_input() {
    std::thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(|| {
            for (language, unit) in [(Rattle, "("), (Rattle, "/*"), (Antt, "{-")] {
                let text = unit.repeat(100_000);
                let output = scan(language, &text);
                assert_eq!(output.diagnostics.len(), 1);
                assert_eq!(output.diagnostics[0].cause, Cause::NestingLimit);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
