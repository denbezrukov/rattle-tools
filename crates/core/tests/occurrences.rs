use rattle_tools_core::{Limits, Site, Span, collect_sites, parse_rattle};

const BASE: &str = include_str!("../../../fixtures/m1/a/src/lib.rt");

fn sites(source: &str) -> Vec<Site> {
    let file = parse_rattle(source, Limits::default());
    assert_eq!(file.diagnostics(), [], "{source}");
    collect_sites(source, &file)
}

fn written(source: &str, span: Span) -> &str {
    &source[span.start() as usize..span.end() as usize]
}

fn members(source: &str) -> Vec<&str> {
    sites(source)
        .into_iter()
        .map(|site| written(source, site.member.unwrap()))
        .collect()
}

#[test]
fn member_sites() {
    let span = |from, to| Span::checked(BASE, from, to).unwrap();
    assert_eq!(
        sites(BASE),
        [
            Site {
                owner: span(310, 314),
                qualifier: span(370, 375),
                dot: span(375, 376),
                member: Some(span(376, 382)),
                insertion: span(376, 376),
            },
            Site {
                owner: span(685, 688),
                qualifier: span(734, 739),
                dot: span(739, 740),
                member: Some(span(740, 746)),
                insertion: span(740, 740),
            },
        ]
    );
}

#[test]
fn trailing_dot() {
    let mut source = BASE.to_owned();
    source.drain(740..751);
    assert_eq!(&source[734..741], "specs.}");
    let result = sites(&source);
    assert_eq!(result.len(), 2);
    assert_eq!(written(&source, result[0].member.unwrap()), "larger");
    assert_eq!(result[1].owner, Span::checked(&source, 685, 688).unwrap());
    assert_eq!(result[1].dot, Span::checked(&source, 739, 740).unwrap());
    assert_eq!(
        result[1].insertion,
        Span::checked(&source, 740, 740).unwrap()
    );
    assert_eq!(result[1].member, None);
}

#[test]
fn only_direct_references_in_guest_code_count() {
    let source = r#"
        // specs.comment
        fn demo() ensures {
            "specs.string" {- specs.ignore {- specs.skip -} -}
            -- specs.line
            other.specs.wrong (v).specs.wrong specs.io.Own specsβ.name
            (specs.ok).projection
        } {
            let v = specs.host;
            m::<T>!(prove!{specs.hidden});
            prove!{specs.live}
        }
    "#;
    assert_eq!(members(source), ["ok", "live"]);
    for site in sites(source) {
        assert_eq!(written(source, site.owner), "demo");
    }
}

#[test]
fn unicode_and_escaped_atoms_keep_their_full_spelling() {
    let source = "// 🦀\r\nfn f() requires { λ x. «specs».«in» specs.◌«if»◌ specs.β₁ specs.0≤x specs.x] } {}";
    assert_eq!(members(source), ["«in»", "◌«if»◌", "β₁", "0≤x", "x]"]);
    let found = sites(source);
    assert_eq!(written(source, found[0].qualifier), "«specs»");
    for site in found {
        assert_eq!(written(source, site.dot), ".");
        assert_eq!(site.dot.start(), site.qualifier.end());
        assert_eq!(site.insertion.start(), site.member.unwrap().start());
        assert_eq!(site.dot.end(), site.insertion.end());
    }
}

#[test]
fn invalid_segments_and_longer_paths_do_not_supply_partial_members() {
    for name in [
        "a.b",
        "«a.b»",
        "«»",
        "«_»",
        "«?x»",
        "«deriving»",
        "abc«x»",
        "12«x»",
        "«x»1_",
        "beta\u{200b}unknown",
        "«x»y",
        "a◌◌b",
        "◌",
        "1__2",
        "0X4",
        "4294967296",
        "0x1_0000_0000",
    ] {
        let source = format!("fn demo() ensures {{ specs.{name} specs.kept }} {{}}");
        assert_eq!(members(&source), ["kept"], "{name}");
    }
    let source = "fn f() ensures { specs.0xff specs.4_294_967_295 specs.42name } {}";
    assert_eq!(members(source), ["0xff", "4_294_967_295", "42name"]);
}

#[test]
fn a_field_list_respects_the_opening_column() {
    let source = "fn f() ensures {\n  pub open A use a\n    specs.field\n  specs.first\n  use { specs.ignored { specs.inner } } specs.second } {}";
    assert_eq!(members(source), ["first", "second"]);
    let multiline = "fn f() ensures {\n  open A use specs.field\n  specs.after } {}";
    assert_eq!(members(multiline), ["after"]);
    let dotted = "fn f() requires { specs.use { specs.name } x.open use specs.y } {}";
    assert_eq!(members(dotted), ["use", "name", "y"]);
}

#[test]
fn no_recovery_across_comments_or_spaces() {
    let source = "fn f() ensures { specs .x specs{- ok -}.x specs. y specs.{- ok -}z } {}";
    let found = sites(source);
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|s| s.member.is_none()));
}

#[test]
fn reject_mismatched_source_and_keep_trusted_prefixes() {
    let source = "fn f() ensures { specs.sure } {} fn g() ensures { specs.lost";
    let file = parse_rattle(source, Limits::default());
    assert!(!file.diagnostics().is_empty());
    assert!(collect_sites("🦀", &file).is_empty());
    let found = collect_sites(source, &file);
    assert_eq!(found.len(), 1);
    assert_eq!(written(source, found[0].member.unwrap()), "sure");
    let broken = BASE.replacen("x.score()", "", 1);
    assert_eq!(
        sites(&broken)[1].member,
        Some(Span::checked(&broken, 731, 737).unwrap())
    );
}

#[test]
fn an_invalid_multiline_start_cannot_supply_a_member() {
    let source = "fn f() ensures {open A use specs.field\n  specs.after } {}";
    let file = parse_rattle(source, Limits::default());
    assert_eq!(file.diagnostics().len(), 1);
    assert_eq!(file.diagnostics()[0].code, "syntax.expectedLineBreak");
    assert!(collect_sites(source, &file).is_empty());
}

#[test]
fn no_site_within_a_malformed_occurrence() {
    for name in [
        "specs.12«x»",
        "specs.«x»1_",
        "specs.0xff«x»",
        "specs.beta\u{200b}unknown",
        "specs.x.1__2",
        "specs.x..z",
        "specs.a.0xvv",
        "specs..name",
        "specs.12«_»",
        "x\u{200b}specs.name",
        "0xGG«specs».name",
    ] {
        let source = format!("fn demo() ensures {{ {name} }} {{}}");
        assert!(sites(&source).is_empty(), "{name}");
    }
}

#[test]
fn the_two_dot_rest_marker_is_not_a_projection() {
    let source = "fn f() requires { ..specs.value (..«specs».«x») .specs.fake a..specs.fake } {}";
    assert_eq!(members(source), ["value", "«x»"]);
}

#[test]
fn a_byte_spelling_cannot_join_an_escaped_atom() {
    let source = "fn f() requires { specs.«a»b'q' specs.ok } {}";
    assert_eq!(members(source), ["ok"]);
}

#[test]
fn tight_operators_are_part_of_a_name_even_when_tokenized_as_punctuation() {
    for op in ["=", "|", ":"] {
        for name in [
            format!("{op}«specs».value"),
            format!("specs.«in»{op}"),
            format!("specs.◌«in»{op}"),
        ] {
            let source = format!("fn demo() requires {{ {name} specs.ok }} {{}}");
            assert_eq!(members(&source), ["ok"], "{name}");
        }
        let source =
            format!("fn f() requires {{ {op} «specs».x specs.«in» {op} specs.«in»◌{op} }} {{}}");
        assert_eq!(members(&source), ["x", "«in»", &format!("«in»◌{op}")]);
    }
    let source =
        "fn f() requires { [«specs».value ] [ specs.«in»] [ specs.good ] {!specs.«in»!} } {}";
    assert_eq!(members(source), ["good", "«in»"]);
}

#[test]
fn only_qualifying_dots_join_listing_keywords() {
    for phrase in [
        "open M use. specs.x",
        "open. use specs.x",
        "use { y.open } use specs.x",
        "open M use. { specs.x }",
        "open M use y.use specs.x",
    ] {
        let source = format!("fn f() ensures {{\n {phrase}\n}} {{}}");
        assert!(sites(&source).is_empty(), "{phrase}");
    }
    for phrase in [
        "open M use y.open specs.x",
        "open M use { y.open } specs.x",
        "y.open M use specs.x",
        "open M use.x specs.x",
        "open M use\n open.x use specs.x",
    ] {
        let source = format!("fn f() ensures {{\n {phrase}\n}} {{}}");
        assert_eq!(members(&source), ["x"], "{phrase}");
    }
}

#[test]
fn aligned_closers_continue_an_open_until_use() {
    for (open, close) in [("(", ")"), ("{", "}"), ("⦃", "⦄"), ("[ ", "]"), ("", "!")] {
        let source = format!(
            "fn f() requires {{\n open {open}A\n {close} use\n    specs.field\n specs.after\n}} {{}}"
        );
        assert_eq!(members(&source), ["after"], "{close}");
    }
    let source = "fn f() ensures {\n  open A use y\n  ! specs.after\n} {}";
    assert_eq!(members(source), ["after"]);
}
