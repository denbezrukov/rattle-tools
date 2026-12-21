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
        assert!(!(rebuilt.ends_with('\r') && part.starts_with('\n')));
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
fn crlf_belongs_to_trivia_after_comments_and_damage() {
    for (language, prefix, kind) in [
        (Rattle, "//a", LineComment),
        (Antt, "--β", LineComment),
        (EmbeddedAntt, "--", LineComment),
        (Antt, "«α", Damaged),
        (EmbeddedAntt, "\"x\\", Damaged),
    ] {
        let text = format!("{prefix}\r\nnext");
        let output = scan(language, &text);
        let first = output.tokens[0];
        assert_eq!((first.kind, slice(&text, first.span)), (kind, prefix));
        let gap = output.tokens[1];
        assert_eq!((gap.kind, slice(&text, gap.span)), (Whitespace, "\r\n"));
        assert_eq!(output.tokens[2].kind, Word);
        if kind == Damaged {
            assert_eq!(output.diagnostics.len(), 1);
            assert_eq!(output.diagnostics[0].span, first.span);
        } else {
            assert!(output.diagnostics.is_empty());
        }

        let limited = lex(
            language,
            &text,
            Limits {
                max_tokens: 1,
                max_nesting: 1,
            },
        );
        assert_lossless(&text, &limited.tokens);
        let tail = limited.tokens[1];
        assert_eq!(
            (tail.kind, slice(&text, tail.span)),
            (Unscanned, "\r\nnext")
        );
        let refusal = limited.diagnostics.last().unwrap();
        assert_eq!(refusal.cause, Cause::TokenLimit);
        assert_eq!(refusal.span.start(), tail.span.start());
    }

    // Only the CR immediately before LF belongs to the line ending.
    assert_eq!(pieces(Rattle, "//a\rb\r\r\n"), [(LineComment, "//a\rb\r")]);
    assert_eq!(pieces(Antt, "--a\r"), [(LineComment, "--a\r")]);
    assert_eq!(
        pieces(Rattle, "\"a\r\nb\""),
        [(StringLiteral, "\"a\r\nb\"")]
    );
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
fn rattle_punctuation_uses_the_longest_match() {
    for spelling in [
        "<<=", ">>=", "..=", "<=", ">=", "==", "!=", "+=", "-=", "*=", "/=", "%=", "&=", "|=",
        "^=", "->", "=>", "&&", "||", "::", "(", ")", "[", "]", "{", "}", ",", ";", "?", "#", "@",
    ] {
        for end in 1..=spelling.len() {
            let prefix = &spelling[..end];
            assert_eq!(pieces(Rattle, prefix), [(Punctuation, prefix)]);
        }
    }
    assert_eq!(
        pieces(Rattle, ">>==..=>"),
        [
            (Punctuation, ">>="),
            (Punctuation, "="),
            (Punctuation, "..="),
            (Punctuation, ">")
        ]
    );
}

#[test]
fn rattle_charges_once_per_non_ascii_run() {
    let text = "β🦀 end";
    let out = lex(
        Rattle,
        text,
        Limits {
            max_tokens: 3,
            max_nesting: 0,
        },
    );
    assert_lossless(text, &out.tokens);
    assert!(out.diagnostics.is_empty());
    assert_eq!(pieces(Rattle, text), [(Unknown, "β🦀"), (Word, "end")]);
    assert_eq!(
        pieces(Rattle, "αβ$$δω."),
        [
            (Unknown, "αβ"),
            (Unknown, "$"),
            (Unknown, "$"),
            (Unknown, "δω"),
            (Punctuation, ".")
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
        for text in ["3kg", "0≤n", "0b1→x", "_1", "1_2kg", "0x+", "0Xλ"] {
            assert_eq!(pieces(language, text), [(Word, text)]);
        }
        assert_eq!(pieces(language, "«31»"), [(EscapedName, "«31»")]);
    }
}

#[test]
fn malformed_antt_numerals_are_not_names() {
    for language in [Antt, EmbeddedAntt] {
        for text in [
            "0x", "0b2", "0o8", "0XFF", "0O7", "0B0", "0x1g", "0x_F", "1_", "2__3",
        ] {
            assert_eq!(pieces(language, text), [(Unknown, text)]);
        }
        assert_eq!(
            pieces(language, "«0b2».x"),
            [(EscapedName, "«0b2»"), (Punctuation, "."), (Word, "x")]
        );
    }
}

#[test]
fn forbidden_characters_interrupt_antt_words() {
    for language in [Antt, EmbeddedAntt] {
        for separator in [
            "\0",
            "\u{7f}",
            "\u{a0}",
            "\u{2028}",
            "\u{200b}",
            "\u{feff}",
            "\u{202e}",
            "\u{378}",
            "\u{e000}",
            "\u{2800}",
            "\u{5d0}",
            "\u{e0100}",
            "\u{10ffff}",
        ] {
            let text = format!("a{separator}b");
            assert_eq!(
                pieces(language, &text),
                [(Word, "a"), (Unknown, separator), (Word, "b")]
            );
        }
        // Include a combining accent, the end of the soft-hyphen range,
        // and a CJK character added in Unicode 15.1.
        let visible = "e\u{301}β🦀\u{ae}\u{2ebf0}";
        assert_eq!(pieces(language, visible), [(Word, visible)]);
    }
}

#[test]
fn invalid_separators_are_not_host_gaps() {
    for text in ["b'}'\u{a0}x", "\u{200b}b'}' "] {
        assert!(pieces(Antt, text).contains(&(Byte, "b'}'")));
        assert!(pieces(EmbeddedAntt, text).contains(&(Punctuation, "}")));
    }
    for language in [Antt, EmbeddedAntt] {
        assert!(pieces(language, "x\u{2028}-- }").contains(&(Punctuation, "}")));
    }
}

#[test]
fn dotted_antt_brackets_are_name_segments() {
    for mode in [Antt, EmbeddedAntt] {
        for text in ["M.[", "M.]", "(M).[", "[.x", "].«in»", "M.[.x", "«M».]"] {
            let tokens = pieces(mode, text);
            assert!(
                tokens
                    .iter()
                    .any(|&(kind, s)| kind == Word && matches!(s, "[" | "]")),
                "{text:?}"
            );
            assert!(tokens.contains(&(Punctuation, ".")));
        }
        for text in [
            "[", "M. [", "M.{-x-}[", "[. {-x-}", "[.--x", "..[", "[..", "[.{}",
        ] {
            assert!(pieces(mode, text).contains(&(Punctuation, "[")), "{text:?}");
        }
        let limits = Limits {
            max_tokens: 32,
            max_nesting: 1,
        };
        for text in ["M.[ (x)", "(M).[ (x)", "[.x (y)", "M.«[» (x)"] {
            let out = lex(mode, text, limits);
            assert_lossless(text, &out.tokens);
            assert!(out.diagnostics.is_empty(), "{text:?}");
        }
        for text in ["[ M.], [ x ] ]", "[ M.«]», [ x ] ]", "[ ].x, [ x ] ]"] {
            let out = lex(mode, text, limits);
            assert_lossless(text, &out.tokens);
            assert_eq!(out.diagnostics.len(), 1, "{text:?}");
            assert_eq!(out.diagnostics[0].cause, Cause::NestingLimit);
            assert_eq!(
                out.diagnostics[0].span.start() as usize,
                text.rfind('[').unwrap()
            );
        }
    }
}

#[test]
fn tight_antt_holes_preserve_brackets_and_host_braces() {
    for mode in [Antt, EmbeddedAntt] {
        for text in ["{![ x ]!}", "{! [ x ] !}", "{![ x ] !}", "{! [ x ]!}"] {
            assert_eq!(
                pieces(mode, text),
                [
                    (Punctuation, "{"),
                    (Punctuation, "!"),
                    (Punctuation, "["),
                    (Word, "x"),
                    (Punctuation, "]"),
                    (Punctuation, "!"),
                    (Punctuation, "}"),
                ]
            );
            let out = lex(
                mode,
                text,
                Limits {
                    max_tokens: 32,
                    max_nesting: 1,
                },
            );
            assert_lossless(text, &out.tokens);
            assert_eq!(out.diagnostics.len(), 1);
            assert_eq!(out.diagnostics[0].cause, Cause::NestingLimit);
            assert_eq!(
                out.diagnostics[0].span.start() as usize,
                text.find('[').unwrap()
            );
            let followed = format!("{text} (x)");
            let exact = lex(
                mode,
                &followed,
                Limits {
                    max_tokens: 32,
                    max_nesting: 2,
                },
            );
            assert_lossless(&followed, &exact.tokens);
            assert!(exact.diagnostics.is_empty());
        }
        let nested = pieces(mode, "{!{!a!}b!}");
        assert_eq!(
            nested.iter().filter(|&&t| t == (Punctuation, "!")).count(),
            4
        );
        assert!(nested.contains(&(Word, "a")) && nested.contains(&(Word, "b")));
        for text in [
            "use M.{!}",
            "open r use {!}",
            "open r use {- x -} {!}",
            "open r use { {!} }",
        ] {
            assert!(pieces(mode, text).contains(&(Word, "!")), "{text:?}");
        }
        assert_eq!(pieces(mode, "x!}"), [(Word, "x!"), (Punctuation, "}")]);
    }
}

#[test]
fn hole_markers_respect_cursor_and_token_boundaries() {
    let text = "{{!x!}}";
    let mut cursor = TokenCursor::new(
        text,
        Limits {
            max_tokens: 7,
            max_nesting: 2,
        },
    );
    for (offset, ch) in text.char_indices() {
        let mode = if (1..6).contains(&offset) {
            EmbeddedAntt
        } else {
            Rattle
        };
        let t = cursor.next_token(mode).unwrap();
        assert_eq!(t.span.start() as usize, offset);
        assert_eq!(slice(text, t.span), ch.to_string());
        assert_eq!(t.kind, if ch == 'x' { Word } else { Punctuation });
    }
    assert_eq!(cursor.next_token(Rattle).unwrap().kind, Eof);
    assert!(cursor.next_token(Rattle).is_none());
    assert!(cursor.diagnostics().is_empty());

    // Refuse between the two pieces of either marker without emitting
    // a pending piece a second time.
    for max_tokens in [1, 4] {
        let out = lex(
            Antt,
            "{!x!}",
            Limits {
                max_tokens,
                max_nesting: 1,
            },
        );
        assert_lossless("{!x!}", &out.tokens);
        assert_eq!(out.tokens[max_tokens].kind, Unscanned);
        assert_eq!(out.tokens[max_tokens].span.start() as usize, max_tokens);
        assert_eq!(out.diagnostics.len(), 1);
        assert_eq!(out.diagnostics[0].cause, Cause::TokenLimit);
    }
}

#[test]
fn mismatched_hole_closers_do_not_release_nesting() {
    for mode in [Antt, EmbeddedAntt] {
        for (text, depth) in [("{! x } (y)", 1), ("{!} (y)", 1), ("{! { x !} (y)", 2)] {
            let out = lex(
                mode,
                text,
                Limits {
                    max_tokens: 32,
                    max_nesting: depth,
                },
            );
            assert_lossless(text, &out.tokens);
            assert_eq!(out.diagnostics.len(), 1, "{text:?}");
            assert_eq!(out.diagnostics[0].cause, Cause::NestingLimit);
            assert_eq!(
                out.diagnostics[0].span.start() as usize,
                text.find('(').unwrap()
            );
        }
        for text in [
            "{!!} (y)",
            "{! x !} (y)",
            "use M.{!} (y)",
            "open r use {!} (y)",
        ] {
            let out = lex(
                mode,
                text,
                Limits {
                    max_tokens: 32,
                    max_nesting: 1,
                },
            );
            assert_lossless(text, &out.tokens);
            assert!(out.diagnostics.is_empty(), "{text:?}");
        }
    }
}

#[test]
fn antt_nesting_tracks_real_openers_across_repetitions() {
    let deep = format!("{}x {}", "[ M.], ".repeat(300), "] ".repeat(300));
    for mode in [Antt, EmbeddedAntt] {
        for flat in ["M.[ ", "{![ x ]!} ", "{! [ x ]!} "] {
            assert!(
                scan(mode, &flat.repeat(300)).diagnostics.is_empty(),
                "{flat:?}"
            );
        }
        let out = scan(mode, &deep);
        assert_eq!(out.diagnostics.len(), 1);
        assert_eq!(out.diagnostics[0].cause, Cause::NestingLimit);
        assert_eq!(
            out.diagnostics[0].span.start() as usize,
            Limits::default().max_nesting * "[ M.], ".len()
        );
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
fn short_fragments_keep_token_and_diagnostic_boundaries() {
    let fragments = [
        "//", "--", "/*", "{-", "\"", "«", "»", "b'", "}", "x", "0x", "1_", "αβ", "\0", "\u{a0}",
        "\r", "\n", "\r\n",
    ];
    let limits = Limits {
        max_tokens: 2,
        max_nesting: 1,
    };
    for left in fragments {
        for middle in fragments {
            for right in fragments {
                let text = format!("{left}{middle}{right}");
                for mode in [Rattle, Antt, EmbeddedAntt] {
                    let output = lex(mode, &text, limits);
                    assert_lossless(&text, &output.tokens);
                    assert!(output.tokens.len() <= limits.max_tokens + 2);
                    for diagnostic in output.diagnostics {
                        for offset in [diagnostic.span.start(), diagnostic.span.end()] {
                            let (before, after) = text.split_at(offset as usize);
                            assert!(
                                !(before.ends_with('\r') && after.starts_with('\n')),
                                "{text:?}"
                            );
                        }
                    }
                }
            }
        }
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
