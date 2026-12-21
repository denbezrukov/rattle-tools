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

#[test]
fn contextual_words_in_reference_types_and_bounds() {
    for head in [
        "-> &&spec",
        "-> &'a &spec",
        "-> &pin mut spec",
        "-> spec where T: ?spec",
        "-> fn() -> spec",
        "-> impl Fn() -> spec",
        "-> &spec where T: ?always",
    ] {
        let text = format!("fn f() {head} {{ specs.x }}");
        let file = clean(&text);
        assert!(file.regions().is_empty(), "{text}");
        assert_eq!(part(&text, file.items()[0].body.unwrap()), "{ specs.x }");
        let text = format!("fn f() {head} spec {{ specs.x }} {{}}");
        let file = clean(&text);
        let [r] = file.regions() else {
            panic!("{text}")
        };
        assert_eq!(r.keyword.start() as usize, text.rfind("spec {").unwrap());
        assert_eq!(r.name, None);
    }
}

#[test]
fn a_new_item_does_not_supply_the_previous_body() {
    for first in ["fn f()", "fn f() ensures { x }"] {
        for next in [
            "fn g() ensures { specs.x } {}",
            "pub struct S {}",
            "impl S {}",
            "trait S {}",
            "mod g {}",
            "pub async fn g() {}",
        ] {
            let text = format!("{first} {next}");
            let file = parse_rattle(&text, Limits::default());
            assert!(
                file.diagnostics()
                    .iter()
                    .any(|d| d.code == "syntax.expectedBody"),
                "{text}"
            );
            assert_eq!(file.items().len(), 2, "{text}");
            assert!(file.items()[0].body.is_none());
            assert_eq!(part(&text, file.items()[1].body.unwrap()), "{}");
            for r in file
                .regions()
                .iter()
                .filter(|r| part(&text, r.interior).contains("specs.x"))
            {
                assert_eq!(part(&text, r.owner), "g");
            }
        }
    }
    for text in [
        "fn f() -> unsafe fn(u8) -> u8 {}",
        "fn f<T: Fn()>() -> impl T {}",
        "fn f() -> extern \"C\" fn() {}",
        "fn f() -> fn() -> fn() {}",
        "fn f() -> X where T: Fn(fn()) {}",
    ] {
        assert_eq!(clean(text).items().len(), 1, "{text}");
    }
}

#[test]
fn uncertain_host_suffix_is_not_a_source_of_jumps() {
    for s in ["{", "\"", "/*"] {
        let text = format!(
            "fn before() ensures {{ ok }} {{}} fn f() {{ prove! {{ {{- {s} -}} x }} }} fn g() ensures {{ specs.x }} {{}}"
        );
        let file = parse_rattle(&text, Limits::default());
        assert!(
            file.diagnostics()
                .iter()
                .any(|d| d.code == "syntax.bodyBoundary"),
            "{text}"
        );
        assert!(!file.regions()[0].damaged);
        assert!(file.regions()[1..].iter().all(|r| r.damaged), "{text}");
    }
    for bracket in ["(", ")", "[", "]"] {
        let text = format!("fn f() {{ fn g() ensures {{ {{- {bracket} -}} specs.x }} {{}} }}");
        let file = parse_rattle(&text, Limits::default());
        assert!(file.regions()[0].damaged, "{text}");
    }
    clean("fn f() { prove! { {- ( -} specs.x } }");
}

#[test]
fn unpaired_closers_do_not_establish_a_site() {
    for text in [
        "fn f()) ensures { specs.x } {}",
        "fn f() ensures {x)} {}",
        "fn f() ensures {x([)])} {}",
        "fn f() ensures { ] } {}",
        "fn f() ensures { specs.x ] } {}",
    ] {
        let file = parse_rattle(text, Limits::default());
        assert!(!file.diagnostics().is_empty(), "{text}");
        assert!(file.regions().iter().all(|r| r.damaged), "{text}");
    }
    // In the surface language x] is one name segment. Only the
    // freestanding bracket in the previous case closes a group.
    clean("fn f() ensures { M.] } {}");
    clean("fn f() ensures { specs.x] } {}");
}

#[test]
fn nested_refusal_keeps_only_validated_regions() {
    for tail in [
        "prove! { «a{{}}b» } }",
        "prove! { «a/* /* */ */b» } }",
        "prove! { specs.x } ((((",
    ] {
        let text = format!("fn ok() spec {{ ok }} {{}} fn f() {{ {tail}");
        if tail.ends_with('}') {
            clean(&text);
        }
        let file = parse_rattle(
            &text,
            Limits {
                max_nesting: 3,
                ..Limits::default()
            },
        );
        lossless(&text, &file);
        assert!(
            file.diagnostics()
                .iter()
                .any(|d| d.code == "resource.limit"),
            "{text}"
        );
        assert!(
            !file
                .diagnostics()
                .iter()
                .any(|d| d.code == "syntax.bodyBoundary"),
            "{text}"
        );
        assert!(!file.regions()[0].damaged);
        assert!(file.regions()[1].damaged);
    }
}

#[test]
fn macro_types_do_not_consume_signatures() {
    for ty in ["m!()", "t::m!{x}", "T<m![]>"] {
        let text = format!("fn f() -> {ty} ensures {{ specs.x }} {{ x }}");
        let file = clean(&text);
        assert_eq!(file.macro_groups().len(), 1);
        assert_eq!(file.items().len(), 1);
        assert_eq!(file.regions().len(), 1);
        assert_eq!(part(&text, file.regions()[0].owner), "f");
    }
    let file = clean("fn f() { return !{ prove! { specs.x }; true }; }");
    assert_eq!(file.regions().len(), 1);
    let file = parse_rattle("trait S { fn f() ensures { x } }", Limits::default());
    assert_eq!(file.diagnostics()[0].code, "syntax.expectedBody");
    assert!(file.items()[1].damaged);
}

#[test]
fn final_ghost_field_has_an_optional_comma() {
    for comma in ["", ","] {
        let fields = format!("pin a: A, pub ghost b: {{ x }}{comma}");
        for text in [
            format!("struct B {{ {fields} }}"),
            format!("enum E {{ A, B {{ {fields} }} }}"),
            format!("struct A(pub (u8, u8)); struct B {{ {fields} }} struct C<T>(T) where T: D;"),
        ] {
            let file = clean(&text);
            assert_eq!(file.regions().len(), 1);
            assert_eq!(part(&text, file.regions()[0].owner), "b");
        }
    }
    for text in ["trait S { ghost x: { T } }", "impl S { ghost x = { y } }"] {
        let file = parse_rattle(text, Limits::default());
        assert_eq!(file.diagnostics()[0].code, "syntax.expectedBody");
    }
}

#[test]
fn result_type_can_borrow_an_opaque_type() {
    for ty in [
        "&'a impl T",
        "&&'a impl T",
        "&'a mut impl T",
        "&'a pin mut spec",
        "&pin const spec",
        "&'a pin const impl T",
        "&&'a mut spec",
    ] {
        for clause in ["", "ensures { specs.x }"] {
            let text = format!("fn f<'a>() -> {ty} {clause} {{ body }}");
            let file = clean(&text);
            assert_eq!(file.items().len(), 1, "{text}");
            assert_eq!(part(&text, file.items()[0].body.unwrap()), "{ body }");
            assert_eq!(
                file.regions().len(),
                usize::from(!clause.is_empty()),
                "{text}"
            );
        }
    }
}

#[test]
fn nested_signature_groups_belong_to_the_declaration() {
    for signature in [
        "fn g(x: [u8; 3])",
        "fn g(x: fn([u8; 4]))",
        "fn g(x: fn() -> [u8; 4]) -> [u8; 3]",
        "fn g<#[allow(a)] T>(x: [T; 10])",
        "fn g(x: [u8; { 3 }])",
        "fn g<T>() where T: Fn([u8; 3])",
    ] {
        let text = format!("fn f() {{ {signature} ensures {{ specs.x }} {{}} }}");
        let file = clean(&text);
        assert_eq!(file.items().len(), 2, "{text}");
        assert_eq!(part(&text, file.items()[1].body.expect(&text)), "{}");
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].owner), "g");
    }
}

#[test]
fn comparisons_cannot_hide_braced_expressions() {
    for op in ["<", ">", "==", "<=", "&&", "< b && c <"] {
        let text = format!("fn f() {{ foo(a {op} b, {{ prove! {{ specs.x }}; true }}); }}");
        let file = clean(&text);
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(file.regions()[0].kind, RegionKind::Proof);
        assert_eq!(part(&text, file.regions()[0].owner), "f");
    }
}

#[test]
fn nested_macro_type_and_proof_use_different_grammars() {
    let text = "fn outer() { fn g() -> prove!{Ty} ensures { specs.x } { prove!{ ok }; value } }";
    let file = clean(text);
    assert_eq!(file.macro_groups().len(), 1);
    let [clause, proof] = file.regions() else {
        panic!("{:?}", file.regions())
    };
    assert_eq!(clause.kind, RegionKind::Ensures);
    assert_eq!(proof.kind, RegionKind::Proof);
    assert_eq!(part(text, proof.owner), "g");
    assert_eq!(proof.owner, clause.owner);
}
