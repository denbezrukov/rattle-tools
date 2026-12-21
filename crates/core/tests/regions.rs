use rattle_tools_core::{ItemKind, Limits, RattleFile, RegionKind, Span, TokenKind, parse_rattle};

const CALLER: &str = include_str!("../../../fixtures/m1/a/src/lib.rt");

fn part(text: &str, span: Span) -> &str {
    &text[span.start() as usize..span.end() as usize]
}

fn lossless(text: &str, file: &RattleFile<'_>) {
    let mut next = 0;
    for t in file.tokens() {
        assert_eq!(t.span.start(), next);
        assert_eq!(part(text, t.span).is_empty(), t.kind == TokenKind::Eof);
        next = t.span.end();
    }
    assert_eq!(next as usize, text.len());
    assert_eq!(file.tokens().last().unwrap().kind, TokenKind::Eof);
    for r in file.regions() {
        let start = r.interior.start() as usize;
        assert_eq!(text.as_bytes()[start - 1], b'{');
        if !r.damaged {
            assert_eq!(text.as_bytes()[r.interior.end() as usize], b'}');
        }
        let line = &text[r.line_start as usize..start];
        assert!(!line.contains(['\n', '\r']));
        assert_eq!(line.chars().count(), r.column as usize);
    }
}

fn clean(text: &str) -> RattleFile<'_> {
    let file = parse_rattle(text, Limits::default());
    lossless(text, &file);
    assert_eq!(file.diagnostics(), [], "{text}");
    assert!(file.regions().iter().all(|r| !r.damaged));
    file
}

#[test]
fn clause_ownership() {
    let file = clean(CALLER);
    let functions: Vec<_> = file
        .items()
        .iter()
        .filter(|item| item.kind == ItemKind::Function)
        .map(|item| (part(CALLER, item.name), item.body.is_some()))
        .collect();
    assert_eq!(
        functions,
        [
            ("score", false),
            ("best", true),
            ("max", true),
            ("new", true),
            ("count", true),
            ("ready", true),
            ("pause", true),
        ]
    );
    assert_eq!(
        part(CALLER, file.items().last().unwrap().body.unwrap()),
        "{}"
    );
    assert_eq!(
        file.items()
            .iter()
            .filter(|i| i.kind == ItemKind::Impl)
            .count(),
        2
    );
    assert!(
        file.items()
            .iter()
            .any(|i| i.kind == ItemKind::Trait && part(CALLER, i.name) == "Score")
    );
    assert_eq!(file.regions().len(), 11);
    for (name, start, end) in [("best", 358, 427), ("max", 722, 751)] {
        let r = file
            .regions()
            .iter()
            .find(|r| part(CALLER, r.owner) == name && r.kind == RegionKind::Ensures)
            .unwrap();
        assert_eq!((r.interior.start(), r.interior.end()), (start, end));
        assert!(part(CALLER, r.interior).contains("specs.larger"));
    }
}

#[test]
fn embedded_delimiters() {
    for interior in [
        "\n a {- 6\" -} -- \" }} requires { False\n",
        " P a--b ",
        " P {- a -- b {- } -} -} ",
        "\n P (--}\n) ",
        " \"}\\\"\" b'}' b'\\'' x' «}» ",
        " a // b ",
        "b'",
        "\n b' -- }\n ",
        "\n b'\\ -- }\n ",
        "\n (b')-- }\n ",
        "\n x.b'\"' {- \" -- -} }\n ",
        "\n ..-- }\n ",
        "{![ x ]!}",
        "\r\n  a\r\n",
        "\r x\r",
        "",
        "  🦀 ",
    ] {
        let text = format!("fn x() ensures {{{interior}}} {{}} fn next() {{}}");
        let file = clean(&text);
        assert_eq!(file.regions().len(), 1);
        assert_eq!(part(&text, file.regions()[0].interior), interior);
        assert_eq!(part(&text, file.items()[1].name), "next");
    }
    for text in ["fn f() ensures { x\n y };", "fn f() requires { \r\n x };"] {
        let file = parse_rattle(text, Limits::default());
        assert_eq!(file.diagnostics()[0].code, "syntax.expectedLineBreak");
        assert_eq!(part(text, file.diagnostics()[0].span), "{");
        assert!(file.regions()[0].damaged);
    }
}

#[test]
fn clauses_start_in_grammar_context() {
    let src = "struct spec {} impl<T> always {} fn f() -> &'a mut a::spec {} \
        fn g() -> &'a spec {} fn h() -> spec spec { a } requires* { b } ensures sum { c } \
        ghost limit: { ℕ } {}";
    let file = clean(src);
    let regions = file.regions();
    assert_eq!(regions.len(), 4);
    assert!(regions.iter().all(|r| part(src, r.owner) == "h"));
    assert_eq!(regions[0].kind, RegionKind::Spec);
    assert!(regions[1].starred);
    assert_eq!(part(src, regions[2].name.unwrap()), "sum");
    assert_eq!(part(src, regions[3].name.unwrap()), "limit");
    assert!(clean("fn spec() -> spec {}").regions().is_empty());
    assert!(
        clean("fn f(){ let spec = S {}; m!{ fn x() ensures { fake } {} } }")
            .regions()
            .is_empty()
    );
    let generic = clean("fn f<const N: usize>() -> A<{ N }, { 1 }> where T: B, ensures { x } {}");
    assert_eq!(generic.regions().len(), 1);
}

#[test]
fn body_and_guest_must_agree() {
    let text = "fn f() { prove! { b'}' } } fn after() {}";
    let file = clean(text);
    assert_eq!(file.regions()[0].kind, RegionKind::Proof);
    assert_eq!(part(text, file.regions()[0].interior), " b'}' ");
    let text = "fn f() { prove! { {- } -} x } }";
    assert!(
        !parse_rattle(text, Limits::default())
            .diagnostics()
            .is_empty()
    );
    let good = clean("fn f() ensures { {- } -} x } {}");
    assert_eq!(good.regions().len(), 1);
    let raw = "fn f() { xr#\"x\" } \"# } fn tail() {}";
    let file = parse_rattle(raw, Limits::default());
    assert!(
        !file.diagnostics().is_empty(),
        "a mismatched skipped body cannot be trusted"
    );
}

#[test]
fn damage_and_limits_preserve_the_stream() {
    for end in 0..=CALLER.len() {
        if let Some(prefix) = CALLER.get(..end) {
            let file = parse_rattle(prefix, Limits::default());
            lossless(prefix, &file);
        }
    }
    for limits in [
        Limits {
            max_tokens: 5,
            ..Limits::default()
        },
        Limits {
            max_nesting: 1,
            ..Limits::default()
        },
    ] {
        let text = "fn f() ensures { (x) } {}";
        let file = parse_rattle(text, limits);
        assert!(
            file.diagnostics()
                .iter()
                .any(|d| d.code == "resource.limit")
        );
        lossless(text, &file);
    }
    let text = "fn f() ensures { x } {} fn g() ensures {a";
    let file = parse_rattle(text, Limits::default());
    assert!(!file.diagnostics().is_empty());
    assert!(!file.regions()[0].damaged);
    assert!(file.regions()[1].damaged);
}

#[test]
fn body_after_where_and_adjacent_fields() {
    let text = "fn f<T>() where T: Copy, {} struct S { ghost a: { T }, ghost b: { U }, }";
    let file = clean(text);
    assert_eq!(part(text, file.items()[0].body.unwrap()), "{}");
    assert_eq!(
        file.regions()
            .iter()
            .map(|r| part(text, r.owner))
            .collect::<Vec<_>>(),
        ["a", "b"]
    );
    let text = "ghost x: { T } = { v }; ghost { from M use f };";
    let file = clean(text);
    assert_eq!(file.regions().len(), 3);
    for reg in file.regions() {
        assert_eq!(part(text, reg.keyword), "ghost");
    }
}

#[test]
fn optional_clause_name_can_itself_be_spec() {
    let text = "fn f() ensures spec { x } requires* always { y } {}";
    let file = clean(text);
    let regions = file.regions();
    assert_eq!(regions[0].kind, RegionKind::Ensures);
    assert_eq!(part(text, regions[0].name.unwrap()), "spec");
    assert_eq!(regions[1].kind, RegionKind::Requires);
    assert!(regions[1].starred);
    assert_eq!(part(text, regions[1].name.unwrap()), "always");
}

#[test]
fn nested_proof_and_recovered_next_header() {
    let file = clean("fn f(){ call(prove! { ok }); use_it!(prove! { fake }); }");
    assert_eq!(file.regions().len(), 1);
    assert_eq!(part(file.text(), file.regions()[0].interior), " ok ");
    for prefix in [
        "fn broken() ensures { v }",
        "fn broken() { call( }",
        "fn broken() ensures { (x } {}",
    ] {
        let text = format!("{prefix} fn next() ensures {{ ok }} {{}}");
        let file = parse_rattle(
            &text,
            Limits {
                max_nesting: 2,
                ..Limits::default()
            },
        );
        assert!(!file.diagnostics().is_empty(), "{prefix}");
        assert!(
            !file
                .diagnostics()
                .iter()
                .any(|d| d.code == "resource.limit")
        );
        let last = file.regions().last().unwrap();
        assert_eq!(part(&text, last.owner), "next");
        assert!(!last.damaged);
    }
    assert_eq!(
        parse_rattle("fn missing()", Limits::default()).diagnostics()[0].code,
        "syntax.expectedBody"
    );
}

#[test]
fn malformed_header_cannot_claim_a_guest() {
    for text in ["fn f ensures { x } {}", "fn f(] ensures { x } {}"] {
        let file = parse_rattle(text, Limits::default());
        assert!(!file.diagnostics().is_empty(), "{text}");
        assert!(file.regions().iter().all(|r| r.damaged), "{text}");
    }
    let file = clean("fn f(){ m::prove! { fake } }");
    assert!(file.regions().is_empty());
}

#[test]
fn original_scalar_column_and_paired_guest_leaves() {
    let text = "// 🦀\r\nfn f() /* λ🦀 */ ensures { x } {}";
    let file = clean(text);
    let r = &file.regions()[0];
    assert_eq!(r.line_start, 9);
    assert_eq!(
        r.column,
        "fn f() /* λ🦀 */ ensures {".chars().count() as u32
    );
    let guest = file.tokens()[r.token_range()]
        .iter()
        .map(|t| part(text, t.span))
        .collect::<String>();
    assert_eq!(guest, " x ");
}
