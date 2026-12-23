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

#[test]
fn const_parameter_defaults_do_not_own_item_bodies() {
    for wrapper in ["@", "fn outer() { @ }", "mod m { @ }"] {
        for decl in [
            "struct S<const N: usize = { 3 }> { field: [u8; N] }",
            "struct S<const N: usize = { 3 }> { ghost n: { Nat } }",
            "struct S<const N: usize = { 1 + { 2 } }> { field: T }",
            "struct S<const N: T<U>={ 3 }> { field: T }",
            "struct S<const N: T<U<V>>={ 3 }> { field: T }",
            "enum S<const N: usize = { 3 }> { A, B }",
            "trait S<const N: usize = { 3 }> { fn g(); }",
            "fn S<const N: usize = { 3 }>() ensures { specs.x } { body }",
            "struct S<T: A<<B as C>::D, { 3 }>> { field: T }",
        ] {
            let text = wrapper.replace('@', decl);
            let f = clean(&text);
            let item = f
                .items()
                .iter()
                .find(|i| part(&text, i.name) == "S")
                .expect(&text);
            let body = part(&text, item.body.expect(&text));
            assert!(decl.ends_with(body), "{text}: {body}");
            assert!(body.starts_with("{ "), "{text}");
            assert_eq!(
                f.regions().len(),
                usize::from(decl.contains("ghost") || decl.contains("ensures")),
                "{text}"
            );
        }
    }
}

#[test]
fn completed_lifetime_bounds_allow_contracts() {
    for ty in [
        "impl T + 'a",
        "dyn T + 'static",
        "&'a dyn T + 'a",
        "impl T + 'a + 'b",
        "impl T where 'b: 'a",
        "impl T where U: 'a",
    ] {
        for clause in [
            "requires",
            "ensures",
            "spec",
            "always",
            "total_if",
            "panics_only_if result",
        ] {
            let text = format!("fn f<'a, 'b>() -> {ty} {clause} {{ specs.x }} {{ body }}");
            let file = clean(&text);
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(part(&text, file.regions()[0].interior), " specs.x ");
            assert_eq!(part(&text, file.items()[0].body.unwrap()), "{ body }");
        }
    }
    for ty in [
        "&'a spec",
        "&&'a spec",
        "&'static spec",
        "impl for<'a> spec",
        "impl T + for<'a,'b> spec",
    ] {
        let text = format!("fn f() -> {ty} {{ body }}");
        let file = clean(&text);
        assert!(file.regions().is_empty(), "{text}");
        assert_eq!(part(&text, file.items()[0].body.unwrap()), "{ body }");
    }
}

#[test]
fn contracts_on_closures_and_async_blocks_stay_with_the_enclosing_item() {
    for head in [
        "move |queue|",
        "|a: u8, &b| -> u8",
        "async move |q|",
        "||",
        "async",
        "async move",
        "|a: [u8; 3]| -> [u8; 3]",
        "|| -> impl T",
    ] {
        let text = format!(
            "fn visit() {{ spawn({head} requires cond {{ specs.ok the-fn f }} ensures {{ specs.done }} {{ x }}); }}"
        );
        let file = clean(&text);
        assert_eq!(file.items().len(), 1, "{text}");
        assert_eq!(file.regions().len(), 2, "{text}");
        for r in file.regions() {
            assert_eq!(part(&text, r.owner), "visit");
        }
        assert_eq!(
            part(&text, file.regions()[0].interior),
            " specs.ok the-fn f "
        );
    }
    let file = clean("fn f(){ let x = || ghost z: { T } ensures { specs.x } { 0 }; }");
    assert_eq!(file.regions().len(), 2);
    assert_eq!(file.items().len(), 1);
}

#[test]
fn closures_do_not_hide_an_ordinary_expression_or_declaration() {
    for text in [
        "fn f(){ let g = |x| call(prove! { specs.x }); }",
        "fn f(){ let g = || (prove! { specs.x }); }",
        "fn f(){ async fn g() ensures { specs.x } {} }",
        "fn f(){ let g = async { prove! { specs.x }; }; }",
    ] {
        assert_eq!(clean(text).regions().len(), 1, "{text}");
    }
    for text in [
        "fn f(){ let x = a || spec { field: false }; }",
        "fn f(){ let x = a | b | spec { field: false }; }",
        "fn f(){ let x = || call(spec { field: true }); }",
    ] {
        assert!(clean(text).regions().is_empty(), "{text}");
    }
}

#[test]
fn patterns_after_record_braces_are_not_closures() {
    for s in [
        "let (A { value, .. } | B(value)) = x;",
        "match x { Some((_, A { .. } | B(_))) => false, _ => true }",
        "match x { Some(A { .. } | B { .. } | C) => false, _ => true }",
    ] {
        let text = format!("fn f() {{ {s} }}");
        assert!(clean(&text).regions().is_empty(), "{text}");
    }
}

#[test]
fn closure_contracts_survive_patterns_prefixes_and_hints() {
    for head in [
        "|S { x }|",
        "|S { a: Inner { x } }|",
        "|(a, b), S { x }, [c, ..]|",
        "#[inline] |x|",
        "#[cold] #[allow(unused)] |x|",
        "&|x|",
        "&mut |x|",
        "|| |x|",
        "|y| |x|",
        "|| ||",
        "async move |S { x }|",
    ] {
        let text = format!("fn f() {{ let g = {head} ensures {{ specs.x }} {{ body }}; }}");
        let file = clean(&text);
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].owner), "f");
        assert_eq!(file.regions()[0].kind, RegionKind::Ensures);
    }
}

#[test]
fn contextual_callees_in_a_closure_do_not_hide_proof_arguments() {
    for head in ["||", "move |x|", "async move |x|"] {
        for callee in [
            "spec",
            "spec /* note */",
            "always",
            "total_if",
            "panics_only_if",
            "canceled",
            "spec.method",
            "spec::item",
            "spec * call",
            "for x in iter",
        ] {
            let body = if callee.starts_with("for ") {
                " {}"
            } else {
                ""
            };
            let text = format!(
                "fn f() {{ let g = {head} {callee}(x, {{ prove! {{ specs.x }}; true }}){body}; }}"
            );
            let file = clean(&text);
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(file.regions()[0].kind, RegionKind::Proof);
        }
    }
}

#[test]
fn leading_pattern_bars_do_not_hide_guards_or_initializers() {
    for pattern in [
        "| Some(x)",
        "| A { x }",
        "| A { x } | B(x)",
        "Some(| A(x))",
        "Some((a, | B(x)))",
        "[| A { x }]",
    ] {
        for (expr, kind) in [
            ("q(x, { prove! { specs.x }; true })", RegionKind::Proof),
            ("q(|| ensures { specs.x } { true })", RegionKind::Ensures),
        ] {
            let text = format!("fn f() {{ match v {{ {pattern} if {expr} => x, _ => 0 }} }}");
            let file = clean(&text);
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(file.regions()[0].kind, kind);
            assert_eq!(part(&text, file.regions()[0].owner), "f");
        }
    }
    for (head, end) in [
        ("let (| A(x), y) =", ";"),
        ("if let [| A(x)] =", "{}"),
        ("for (| A(x),) in", "{}"),
    ] {
        let text = format!("fn f() {{ {head} q({{ prove! {{ specs.x }}; v }}) {end} }}");
        assert_eq!(clean(&text).regions().len(), 1, "{text}");
    }
}

#[test]
fn cast_of_a_contextual_name_does_not_hide_a_proof() {
    for name in [
        "value",
        "spec",
        "always",
        "canceled",
        "total_if",
        "panics_only_if",
    ] {
        for cast in ["as usize", "/* c */ as fn(u8) -> u8", "as *const u8"] {
            let text = format!(
                "fn f() {{ let g = || {name} {cast} + q({{ prove! {{ specs.x }}; 1 }}); }}"
            );
            let file = clean(&text);
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(file.regions()[0].kind, RegionKind::Proof);
        }
    }
    for label in ["as_value", "r#as", "sum", "spec"] {
        let text = format!("fn f() {{ let g = || spec {label} {{ specs.x }} {{ true }}; }}");
        let file = clean(&text);
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].name.unwrap()), label);
    }
}

#[test]
fn only_the_functions_own_parameters_establish_ownership() {
    for head in [
        "f<T: Fn()>",
        "f -> (u8)",
        "f<T> where T: Fn()",
        "f<T: Fn((u8,))> -> fn()",
        "f<const K: usize = { count() }>",
        "f<T: Outer<Inner<fn()>>>",
        "f<T: Fn()>(]",
    ] {
        let text =
            format!("fn {head} ensures {{ specs.bad }} {{}} fn next() ensures {{ specs.ok }} {{}}");
        let file = parse_rattle(&text, Limits::default());
        lossless(&text, &file);
        assert!(
            file.diagnostics().iter().any(
                |d| d.code == "syntax.expectedParameters" || d.code == "syntax.unbalancedGroup"
            ),
            "{text}"
        );
        assert_eq!(file.items().len(), 2, "{text}");
        assert!(file.items()[0].damaged, "{text}");
        assert!(!file.items()[1].damaged, "{text}");
        assert_eq!(file.regions().len(), 2, "{text}");
        assert!(file.regions()[0].damaged, "{text}");
        assert!(!file.regions()[1].damaged, "{text}");
    }

    for head in [
        "f()",
        "f<T: Fn()>()",
        "f<T: Fn() -> u8>(t: T) -> (u8)",
        "f<T: Outer<Inner<fn()>>>()",
        "f<T: Outer<u8>=U>()",
        "f<T: Outer<Inner<u8>>=U>()",
        "f<T: Fn(),const K: usize = { count() }>()",
        "f<T /*x*/> /*x*/ () -> fn()",
    ] {
        let text = format!("fn {head} ensures {{ specs.ok }} {{}}");
        let file = clean(&text);
        assert_eq!(file.regions().len(), 1, "{text}");
    }
}

#[test]
fn impl_name_uses_the_implemented_type_outside_generics() {
    for head in [
        "<T: Trait> Wrapper<<T as Trait>::Output>",
        "<T: Trait> Wrapper< <T as Trait>::Output >",
        "<T: Trait> Wrapper<T::Output>",
        "<T: Trait> Outer<<T as Trait>::Output> for crate::Wrapper<T>",
        "<T: Trait<U>=V> Wrapper<T>",
        "<T: Trait<Inner<U>>=V> Wrapper<T>",
        "<T> Outer for &mut Wrapper<T> where T: Trait",
        "Outer for *const Wrapper as Alternate",
        "Outer for Wrapper as Alternate",
        "<T> Outer for <T as Trait>::Wrapper",
    ] {
        let text = format!("impl {head} {{ fn f() ensures {{ specs.x }} {{}} }}");
        let file = clean(&text);
        assert_eq!(file.items().len(), 2, "{text}");
        assert_eq!(part(&text, file.items()[0].name), "Wrapper", "{text}");
        assert_eq!(part(&text, file.regions()[0].owner), "f");
    }
}

#[test]
fn impl_without_a_type_name_uses_the_keyword_and_keeps_methods() {
    for ty in [
        "()",
        "(u64, u8)",
        "(T,)",
        "&mut [u8]",
        "[T; 10]",
        "fn(T) -> U",
        "!",
    ] {
        let text = format!("impl<T> Pick for {ty} {{ fn f() ensures {{ specs.x }} {{}} }}");
        let file = clean(&text);
        let item = &file.items()[0];
        assert_eq!(item.name, item.keyword, "{text}");
        assert_eq!(part(&text, item.name), "impl");
        assert!(item.body.is_some());
        assert_eq!(part(&text, file.regions()[0].owner), "f");
    }
}

#[test]
fn never_type_before_a_body_is_not_a_macro() {
    let file = clean("impl Other for ! { fn f() ensures { specs.x } {} }");
    assert_eq!(file.items().len(), 2);
    assert_eq!(file.regions().len(), 1);
    assert!(file.macro_groups().is_empty());
}

#[test]
fn never_type_behind_a_pointer_or_reference_preserves_the_body() {
    for ty in [
        "!",
        "&!",
        "&mut !",
        "&'a mut !",
        "&'a !",
        "F(A) -> &'a !",
        "F(A) -> dyn Fn() -> &'a !",
        "*const !",
        "*mut !",
        "fn() -> !",
        "[!; 2]",
    ] {
        let text = format!("fn f() -> {ty} {{ prove! {{ specs.x }}; loop {{}} }}");
        let file = clean(&text);
        assert!(file.items()[0].body.is_some(), "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(file.regions()[0].kind, RegionKind::Proof);
        assert!(file.macro_groups().is_empty());
    }
}

#[test]
fn lifetime_binders_do_not_start_a_new_impl_target() {
    for (head, expected) in [
        ("Outer for dyn for<'a> View<'a> + Send", "impl"),
        ("Outer for fn() -> &'static dyn for<'a> View<'a>", "impl"),
        ("Outer for &mut dyn View + for<'a> Other<'a>", "impl"),
        ("Outer for &'a dyn for<'b,'c> View<'b, 'c> as Alias", "impl"),
        ("Outer for for<'a> fn(&'a A) -> U", "impl"),
        ("Outer for impl for<'a> View<'a>", "impl"),
        ("Outer for Box<dyn for<'a> View<'a>>", "Box"),
        ("Outer for <T as Trait>::Receiver", "Receiver"),
        ("Fn() -> T for Wrapper", "Wrapper"),
        ("Fn() -> &'a dyn for<'b> View<'b> for Wrapper", "Wrapper"),
    ] {
        let text = format!("impl {head} {{ fn f() ensures {{ specs.x }} {{}} }}");
        let file = clean(&text);
        let item = &file.items()[0];
        assert_eq!(item.kind, ItemKind::Impl);
        assert_eq!(part(&text, item.name), expected, "{text}");
        assert_eq!(part(&text, file.regions()[0].owner), "f");
    }
}

#[test]
fn labeled_break_can_return_a_closure_with_contracts() {
    for value in ["||", "|x|", "|S { x }|", "move ||", "async move |x|"] {
        for label in ["", "'outer", "/* before */ 'outer /* after */"] {
            let text = format!(
                "fn visit() {{ 'outer: loop {{ break {label} {value} requires {{ specs.ok }} \
                 ensures {{ specs.done }} {{ 0 }}; }} }}"
            );
            let file = clean(&text);
            assert_eq!(file.items().len(), 1, "{text}");
            let [pre, post] = file.regions() else {
                panic!("{text}")
            };
            assert_eq!(
                (pre.kind, post.kind),
                (RegionKind::Requires, RegionKind::Ensures)
            );
            assert_eq!(part(&text, pre.interior), " specs.ok ");
            assert_eq!(part(&text, post.interior), " specs.done ");
            assert_eq!(part(&text, pre.owner), "visit");
            assert_eq!(pre.owner, post.owner);
        }
    }
    let text = "fn f(){ 'a: loop { break 'a x || spec { field: false }; } }";
    assert!(clean(text).regions().is_empty());
}

#[test]
fn opaque_types_do_not_declare_implementations() {
    for before in [
        "type Alias = impl Trait;",
        "type Alias<'a> = &'a impl Trait;",
        "type Alias = Option<impl Trait>;",
        "type Alias = fn() -> impl Trait;",
        "trait Parent { type Child = impl Bound; }",
        "struct S { field: impl Trait, }",
        "fn f() { let x: impl Trait = make(); }",
        "fn f() { let x = value as impl Trait; }",
        "fn f() { type Alias = impl Trait; }",
        "fn f() { let x = call::<impl Trait>(); }",
        "fn f() -> impl Trait {}",
    ] {
        let text = format!("{before} impl Real {{ fn next() ensures {{ specs.x }} {{}} }}");
        let file = clean(&text);
        let mut implementations = file
            .items()
            .iter()
            .filter(|item| item.kind == ItemKind::Impl);
        let item = implementations.next().unwrap();
        assert_eq!(part(&text, item.name), "Real", "{text}");
        assert_eq!(
            item.keyword.start() as usize,
            text.rfind("impl Real").unwrap()
        );
        assert!(implementations.next().is_none(), "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].owner), "next");
    }
}

#[test]
fn implementation_declarations_survive_prefixes() {
    for prefix in [
        "",
        "#[cold]",
        "pub",
        "pub(crate)",
        "final",
        "unsafe",
        "#[cfg(x)] pub(crate) unsafe",
    ] {
        for nested in [true, false] {
            let item = format!("{prefix} impl Trait for Real {{}}");
            let text = if nested {
                format!("fn f() {{ {item} }}")
            } else {
                item
            };
            let file = clean(&text);
            let item = file.items().last().unwrap();
            assert_eq!(item.kind, ItemKind::Impl, "{text}");
            assert_eq!(part(&text, item.name), "Real", "{text}");
            assert_eq!(part(&text, item.body.unwrap()), "{}");
        }
    }
}

#[test]
fn explicit_type_arguments_before_macro_payloads() {
    for path in [
        "m::<T>",
        "m::<Pair<A,B>>",
        "crate::m:: /* gap */ <u8>",
        "<A as B>::m::<[u8; 3]>",
        "m::<fn(i32) -> i32>",
        "m::<{ if x < y { 0 } else { 1 } }>",
        "m::<<A as Trait>::Item>",
        "m::<Wrap<t!()>>",
        "m::<Pair<fn(), [u8; 3]>>",
    ] {
        for (left, right) in [("(", ")"), ("[", "]"), ("{", "}")] {
            let group = format!(
                "{left}fn phantom() ensures {{ specs.no }} {{}} prove! {{ specs.no }}{right}"
            );
            let text = format!(
                "fn f() {{ let v = {path} /*a*/ ! /*b*/ {group}; prove! {{ specs.yes }}; }} fn next() {{}}"
            );
            let file = clean(&text);
            assert_eq!(file.items().len(), 2, "{text}");
            assert_eq!(part(&text, file.items()[1].name), "next");
            assert_eq!(file.regions().len(), 1, "{text}");
            let proof = &file.regions()[0];
            assert_eq!(part(&text, proof.interior), " specs.yes ");
            assert_eq!(proof.owner, file.items()[0].name);
            let tokens = &file.tokens()[file.macro_groups().last().unwrap().clone()];
            assert_eq!(
                &text[tokens[0].span.start() as usize..tokens.last().unwrap().span.end() as usize],
                group
            );
        }
    }
}

#[test]
fn generic_macro_type_does_not_consume_the_following_contract() {
    for ty in [
        "m<T>!{Ty}",
        "m::<T>!()",
        "Wrap<t::m<X>![Ty]>",
        "m<Vec<Vec<T>>>!{Ty}",
    ] {
        let text = format!("fn f() -> {ty} ensures {{ specs.yes }} {{ prove! {{ ok }}; value }}");
        let file = clean(&text);
        assert_eq!(file.macro_groups().len(), 1, "{text}");
        assert_eq!(file.items().len(), 1);
        assert!(file.items()[0].body.is_some());
        assert_eq!(file.regions().len(), 2);
        assert_eq!(file.regions()[0].kind, RegionKind::Ensures);
        assert_eq!(file.regions()[1].kind, RegionKind::Proof);
    }
}

#[test]
fn negation_after_comparison_is_not_a_macro() {
    for lhs in [
        "i >",
        "i >>",
        "i >=",
        "g::<T>() >",
        "g::<T> >",
        "a < i && b >",
        "g::<T> >>",
        "i >>= ",
        "i > /* gap */",
    ] {
        for expr in [
            "(prove! { ok })",
            "[prove! { ok }]",
            "{ prove! { ok }; false }",
        ] {
            let text = format!("fn f() {{ {lhs} !{expr}; }}");
            let file = clean(&text);
            assert!(file.macro_groups().is_empty(), "{text}");
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(file.regions()[0].kind, RegionKind::Proof);
        }
    }
}

#[test]
fn local_type_macros_keep_their_payloads_opaque() {
    for usage in [
        "let x: @ = y;",
        "let x: &mut @ = y;",
        "let _: core::m::@ = v;",
        "let v: Wrapper<@> = v;",
        "let a: [@; 2] = v;",
        "let a: (@, u8) = val;",
        "let a: (u8, @) = val;",
        "let a: (Vec<u8>, @) = val;",
        "type Local = @;",
        "let x = value as @;",
    ] {
        let local = usage.replace('@', "m<Pair<X,Y>>!{prove! { hidden }}");
        let text = format!("fn f() {{ {local} prove! {{ actual }} }}");
        let file = clean(&text);
        assert_eq!(file.macro_groups().len(), 1, "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].interior), " actual ");
    }
}

#[test]
fn comparison_inside_values_leaves_the_proof_visible() {
    for usage in [
        "let x: bool = a < b && c > @;",
        "let _ = S { field: a < b && c > @ };",
        "let r = g(a as T, b < c && d > @);",
        "let x = (z as u32) + 1 < y && g > @;",
        "let x = z as T && b < c && d > @;",
        "let x = z as T * b < c && d > @;",
        "let a = b::<T> < c && d > @;",
        "if a < b && c > @ {}",
    ] {
        let text = format!(
            "fn f() {{ {} }}",
            usage.replace('@', "!{ prove! { actual }; x }")
        );
        let file = clean(&text);
        assert!(file.macro_groups().is_empty(), "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
    }
}

#[test]
fn one_macro_or_an_array_cannot_end_the_surrounding_type() {
    for usage in [
        "let x: (g!{A}, @) = val;",
        "let x: ([T;2], @) = val;",
        "let S { x }: @ = val;",
        "type Local = (A!(), @);",
        "let x = val as (u8, @);",
        "let x = val as a::B<T>::@;",
        "let x = val as <T as Tr>::@;",
        "let x = val as (*mut @, &@);",
        "let x = val as qty<{if ok { 0 } else { 1 }}>!{@};",
        "let x = val as qty::<Box<dyn X + Send>>!{@};",
        "let x = val as qty<dyn Trait + Sync>!{@};",
    ] {
        let local = usage.replace('@', "m<T>!{prove! { hidden }}");
        let text = format!("fn f() {{ {local} prove! {{ actual }} }} fn next() {{}}");
        let file = clean(&text);
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].interior), " actual ");
        assert_eq!(file.items().len(), 2);
    }
}

#[test]
fn ambiguous_angles_after_cast_do_not_hide_the_operand() {
    for expr in [
        "|| value as F < test(@)",
        "value as F < test(@)",
        "value as F < b && d > ![@]",
        "value as F << b >> ![@]",
        "(value as F) < b && d > ![@]",
        "value as F < [@][0]",
        "value as F < { @; x }",
        "value as F < g(@) && d > ![true]",
    ] {
        let text = format!(
            "fn f() {{ let x = {}; }} fn tail() {{}}",
            expr.replace('@', "prove! { live }")
        );
        let file = clean(&text);
        assert!(file.macro_groups().is_empty(), "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(file.regions()[0].kind, RegionKind::Proof);
    }
}

#[test]
fn operators_in_type_arguments_are_local_to_their_argument() {
    for path in ["<T as Tr>::m::", "value as m", "value as m::", "m::"] {
        for args in [
            "-1",
            "A, /* const */ - 2",
            "Outer<<T as Tr>::Inner<-1>>",
            "F<T> + Copy",
            "[u8; N - 1]",
            "[u8; N >> 1]",
            "fn([T; n / 2]) -> U",
            "([u8; if x > y {1} else {2}], [T; {n * 2}])",
            "[[u8; a.len()]; A << 2]",
        ] {
            let text = format!(
                "fn f() {{ let v = {path}<{args}>!(prove!{{hidden}} fn phantom() {{}}); prove!{{shown}}; }} fn tail() {{}}"
            );
            let file = clean(&text);
            assert_eq!(file.macro_groups().len(), 1, "{text}");
            assert_eq!(file.items().len(), 2, "{text}");
            assert_eq!(file.regions().len(), 1, "{text}");
            let proof = &file.regions()[0];
            assert_eq!(part(&text, proof.interior), "shown", "{text}");
            assert_eq!(proof.owner, file.items()[0].name);
        }
    }
}

#[test]
fn nested_comparison_operands_are_still_expressions() {
    for operand in [
        "[a < b && c > ![@]][0]",
        "[x; if ok { @; 1 } else { 2 }][0]",
        "test(x, [@])",
        "-f(@)",
    ] {
        let text = format!(
            "fn f() {{ let v = x as F < {}; }}",
            operand.replace('@', "prove! { real }")
        );
        let file = clean(&text);
        assert!(file.macro_groups().is_empty(), "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
    }
}

#[test]
fn function_inputs_and_pointers_can_be_part_of_a_macro_type() {
    for ty in [
        "m<fn(p: &A) -> B>",
        "m::<fn(p: *const T) -> U>",
        "m<*mut *const T>",
        "m<&'a mut *const T>",
        "m<<A as B<X>>::C<Y>>",
        "m<T>(A, B)",
        "m<T>(fn(x: &A) -> B, [U; 3])",
    ] {
        for form in [
            "fn f() -> @ ensures {real} { x }",
            "fn f() { let x: @ = y; prove!{real} }",
            "fn f() { let x = val as @; prove!{real} }",
        ] {
            let text = form.replace('@', &format!("{ty}!(prove!{{fake}} fn fake() {{}})"));
            let file = clean(&text);
            assert_eq!(file.macro_groups().len(), 1, "{text}");
            assert_eq!(file.items().len(), 1, "{text}");
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(part(&text, file.regions()[0].interior), "real", "{text}");
        }
    }
}

#[test]
fn nested_macro_groups_stay_visible_to_the_body_reader() {
    for usage in [
        "let x: W<(@,u8)> = y;",
        "let x: W<[u8; @]> = y;",
        "let x: W<{3 + @}> = y;",
        "let S { field: @ }: S = v;",
        "let y = f::<fn(@) -> T>(z);",
        "let y = f::<[@; 3]>(z);",
        "let y = f::<{ @ }>(z);",
        "let y = x as F<(@,u8)>;",
    ] {
        let group = "(hidden(,x) fn phantom() {} prove!{fake})";
        let text = format!(
            "fn f() {{ {} prove!{{real}}; }}",
            usage.replace('@', &format!("m::<T>!{group}"))
        );
        let file = clean(&text);
        assert_eq!(file.items().len(), 1, "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].interior), "real", "{text}");
        assert_eq!(file.macro_groups().len(), 1, "{text}");
        let tokens = &file.tokens()[file.macro_groups()[0].clone()];
        assert_eq!(
            &text[tokens[0].span.start() as usize..tokens.last().unwrap().span.end() as usize],
            group
        );
    }
}

#[test]
fn closure_type_groups_keep_macro_arguments_opaque() {
    for usage in [
        "|x: (@, T)| {x}",
        "|x: [@; 2]| {x}",
        "|| -> (@, T) { v }",
        "|| -> [@; 2] { v }",
        "|| -> W<{ @ }> { v }",
        "|x: fn([(@,); 2]) -> T| {x}",
        "|| -> W<([@; 2], T)> {v}",
        "|x: [T; @]| {x}",
        "|S { x: @ }: S| { v }",
    ] {
        for name in ["m", "m::<T>", "modu::m::<T>"] {
            let group = "(hidden(,x) fn phantom() {} prove!{fake})";
            let expression = usage.replace('@', &format!("{name}!{group}"));
            let text = format!("fn f() {{ let y = {expression}; seen(,y); prove!{{real}}; }}");
            let file = clean(&text);
            assert_eq!(file.items().len(), 1, "{text}");
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(part(&text, file.regions()[0].interior), "real", "{text}");
            assert_eq!(file.macro_groups().len(), 1, "{text}");
            let tokens = &file.tokens()[file.macro_groups()[0].clone()];
            assert_eq!(
                &text[tokens[0].span.start() as usize..tokens.last().unwrap().span.end() as usize],
                group,
                "{text}"
            );
        }
    }
}

#[test]
fn nested_closure_types_preserve_proofs_and_contracts() {
    for head in [
        "|x: (prove!{Ty}, [T; prove!{length}])|",
        "|| -> ([T; prove!{length}], prove!(Ty))",
        "move |x: W<{ prove!{length}; N }>| -> fn(prove![Ty])",
    ] {
        let text =
            format!("fn f() {{ let y = {head} ensures {{ specs.yes }} {{ prove!{{body}} }}; }}");
        let file = clean(&text);
        assert_eq!(file.macro_groups().len(), 1, "{text}");
        let regions = file
            .regions()
            .iter()
            .map(|r| (r.kind, part(&text, r.interior), part(&text, r.owner)))
            .collect::<Vec<_>>();
        assert_eq!(
            regions,
            [
                (RegionKind::Proof, "length", "f"),
                (RegionKind::Ensures, " specs.yes ", "f"),
                (RegionKind::Proof, "body", "f"),
            ],
            "{text}"
        );
    }
}

#[test]
fn function_path_macros_keep_their_payloads_in_closure_types() {
    for path in [
        "m()",
        "m(T)",
        "m(Vec<T>)",
        "A::<T>::m(U)",
        "M::m<l>(U)",
        "m(fn(T) -> U, [T; 2])",
        "m() -> (T, U)",
        "m() -> [U; 2]",
        "m() -> !",
        "m() -> &'a mut !",
        "m() -> *const !",
        "m() -> fn(T)",
        "m(A) -> dyn T + 'static",
        "m<l>(A) -> impl T + 'a",
        "m() -> &'a dyn Send + 'a",
        "m() -> fn(X) -> dyn T + 'a +",
        "m() -> impl T + use<'a> +",
        "m() -> dyn for<'a> Tr<'a> +",
        "m() -> dyn T +",
    ] {
        for head in ["|x: (@, T)|", "|| -> [@; 2]", "move |x: W<@>| -> T"] {
            let group = "(hidden(,x) fn phantom() {} prove!{fake})";
            let head = head.replace('@', &format!("{path} !{group}"));
            let text =
                format!("fn f() {{ let y = {head} ensures {{goal}} {{ prove!{{body}} }}; }}");
            let file = clean(&text);
            assert_eq!(file.items().len(), 1, "{text}");
            assert_eq!(file.macro_groups().len(), 1, "{text}");
            let tokens = &file.tokens()[file.macro_groups()[0].clone()];
            assert_eq!(
                &text[tokens[0].span.start() as usize..tokens.last().unwrap().span.end() as usize],
                group,
                "{text}"
            );
            let regions: Vec<_> = file
                .regions()
                .iter()
                .map(|r| (r.kind, part(&text, r.interior)))
                .collect();
            assert_eq!(
                regions,
                [(RegionKind::Ensures, "goal"), (RegionKind::Proof, "body")],
                "{text}"
            );
        }
    }
}

#[test]
fn closure_type_groups_do_not_hide_value_operands() {
    for expression in [
        "|| ![prove!{live}]",
        "|x: (T, U)| !(prove!{live})",
        "|| foo() > !(prove!{live})",
        "|| x as F < foo() && !![prove!{live}][0]",
        "|| x as F < &!![prove!{live}][0]",
        "|| x as F < a + !(prove!{live})",
        "|| x as Fn(A) + ![prove!{live}][0]",
        "|| x as Wrapper<F(A) -> dyn T + 'a> + ![prove!{live}][0]",
        "|x: F(A) -> dyn T + 'a| b + ![prove!{live}][0]",
        "|| 'outer: loop { break 'outer ![prove!{live}]; }",
        "|| -> F(A) -> &'a ! { prove!{live} }",
        "|x: [T; f() > ![prove!{live}][0]]| x",
        "|| -> W<{ f() > ![prove!{live}][0] }> { v }",
    ] {
        let text = format!("fn f() {{ let y = {expression}; }}");
        let file = clean(&text);
        assert!(file.macro_groups().is_empty(), "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].interior), "live", "{text}");
    }
}

#[test]
fn function_segment_bounds_end_at_their_macro() {
    for ty in [
        "F(A) -> dyn Trait + 'static",
        "F(A) -> dyn Send +",
        "F(A) -> impl Trait<U, V> + 'a",
        "F(A) -> dyn Trait<F(B) -> dyn X + 'a> + 'b",
    ] {
        let text = format!(
            "fn f() {{ let y = || x as {ty} !{{prove!{{fake}}}} + ![prove!{{live}}][0]; }}"
        );
        let file = clean(&text);
        assert_eq!(file.macro_groups().len(), 1, "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].interior), "live", "{text}");
    }
}

#[test]
fn nested_macro_results_do_not_end_enclosing_bounds() {
    for bound in [
        "Fn(X) -> M!(a) + 'a",
        "Fn(X) -> M!(a) +",
        "Fn(X) -> &'a M<T>!(a) + 'static",
        "Fn(X) -> prove!{Ty} + 'a",
        "Fn(X) -> F(Y) -> M!(a)!(b) + 'a",
        "Trait<M!(a)> + 'a",
        "Trait<F(T) -> dyn A + 'a!(a)> + 'b",
    ] {
        for usage in [
            "|x: (@, T)| {x}",
            "|| -> @ { v }",
            "v as @ + ![prove!{live}][0]",
        ] {
            let ty = format!("F(A) -> dyn {bound} !(fn phantom() {{}} prove!{{fake}})");
            let text = format!(
                "fn f() {{ let y = {}; prove!{{tail}}; }}",
                usage.replace('@', &ty)
            );
            let file = clean(&text);
            assert_eq!(file.items().len(), 1, "{text}");
            assert_eq!(
                file.macro_groups().len(),
                bound.matches('!').count() + 1,
                "{text}"
            );
            let regions: Vec<_> = file
                .regions()
                .iter()
                .map(|r| part(&text, r.interior))
                .collect();
            let want = if usage.contains("live") {
                vec!["live", "tail"]
            } else {
                vec!["tail"]
            };
            assert_eq!(regions, want, "{text}");
        }
    }
}

#[test]
fn nested_result_bound_lists_close_one_macro_path_at_a_time() {
    for bound in [
        "Fn(B) -> G(C) -> dyn T + 'a !(hidden(,p))",
        "Fn(B) -> G<l>(C) -> impl T + !(hidden(,p))",
        "Fn(B) -> G(C) -> dyn Fn(D) -> H(E) -> impl T + 'a !(p) + 'b !(q)",
        "Fn(B) -> G(C) -> dyn Fn(D) -> M!(p) + 'a !(q)",
        "Fn(B) -> G(C) -> dyn Fn(D) -> dyn T + 'a !(q)",
        "Trait<H(A) -> dyn T + 'a !(p)>",
    ] {
        for usage in [
            "|x: (@, T)| {x}",
            "|| -> W<@> { v }",
            "v as @ + ![prove!{live}][0]",
        ] {
            let ty =
                format!("F(A) -> dyn {bound} + 'z !(hidden(,x) fn phantom() {{}} prove!{{fake}})");
            let text = format!(
                "fn f() {{ let y = {}; prove!{{tail}}; }}",
                usage.replace('@', &ty)
            );
            let file = clean(&text);
            assert_eq!(
                file.macro_groups().len(),
                bound.matches('!').count() + 1,
                "{text}"
            );
            assert_eq!(file.items().len(), 1, "{text}");
            let proofs: Vec<_> = file
                .regions()
                .iter()
                .map(|r| part(&text, r.interior))
                .collect();
            let want = if usage.contains("live") {
                vec!["live", "tail"]
            } else {
                vec!["tail"]
            };
            assert_eq!(proofs, want, "{text}");
        }
    }
}

#[test]
fn casts_keep_type_macros_named_prove_opaque() {
    let payload = "(hidden(,p) fn phantom() {} prove!{fake})";
    for ty in [
        "@",
        "W::<@>",
        "W<@>",
        "W < (@, U) >",
        "W<fn(@) -> U>",
        "(U, @)",
        "fn(@)",
        "fn() -> @",
        "*const @",
        "&'a mut @",
        "[ @; 2 ]",
        "<@ as Tr>::Assoc",
        "W<Outer<@>>",
        "W<[@; N >> 1]>",
        "F(@) -> T",
    ] {
        let target = ty.replace('@', &format!("prove!{payload}"));
        let text = format!(
            "fn f() {{ let y = |x: [T; v as {target}]| ensures {{goal}} {{ prove!{{body}} }}; }}"
        );
        let file = clean(&text);
        assert_eq!(file.items().len(), 1, "{text}");
        assert_eq!(file.macro_groups().len(), 1, "{text}");
        let group = &file.tokens()[file.macro_groups()[0].clone()];
        assert_eq!(
            &text[group[0].span.start() as usize..group.last().unwrap().span.end() as usize],
            payload
        );
        let proofs: Vec<_> = file
            .regions()
            .iter()
            .map(|r| part(&text, r.interior))
            .collect();
        assert_eq!(proofs, ["goal", "body"], "{text}");
    }
}

#[test]
fn proofs_after_a_cast_are_expressions_outside_its_type() {
    for expr in [
        "v as F << test(prove!{live}) >> 2",
        "v as F < test(prove!{live}) | y > 2",
        "v as F < test(prove!{live}) + y > 2",
        "v as F<U> | prove!{live}",
        "|| -> X<{ v as T < prove!{live} }> { x }",
        "|| -> [T; v as T < prove!{live}] { x }",
        "v as F < prove!{live}",
        "v as F < (prove!{live}, U)",
        "v as F < test(prove!{live}) && d > ![true]",
        "v as W<([T; prove!{live}], U)>",
        "v as W::<{ prove!{live} }>",
        "v as W<T> + prove!{live}",
        "v as T | prove!{live}",
        "v as T ^ prove!{live}",
        "v as T <= prove!{live}",
        "v as T % prove!{live}",
        "v as T << prove!{live}",
        "v as T >> prove!{live}",
        "v as T && f(prove!{live})",
        "v as T + (prove!{live})",
        "v as F(A) -> dyn Fn(B) -> dyn T + 'a !(safe) + ![prove!{live}][0]",
    ] {
        let text = format!("fn f() {{ let x = {expr}; }}");
        let file = clean(&text);
        let regions: Vec<_> = file
            .regions()
            .iter()
            .map(|r| part(&text, r.interior))
            .collect();
        assert_eq!(regions, ["live"], "{text}");
        assert_eq!(
            file.macro_groups().len(),
            usize::from(expr.contains("(safe)")),
            "{text}"
        );
    }
}

#[test]
fn cast_operands_after_lifetime_bounds_and_pin_remain_visible() {
    for ty in [
        "F(A) -> dyn T + 'a",
        "F(A) -> impl 'a",
        "pin",
        "crate::pin",
        "&'a pin",
    ] {
        for operator in ["&", "&&", "*", "|", "||", "<"] {
            let text = format!(
                "fn f() {{ let y = |x: [T; v as {ty} {operator} prove!{{shown}}]| {{x}}; }}"
            );
            let file = clean(&text);
            assert!(file.macro_groups().is_empty(), "{text}");
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(part(&text, file.regions()[0].interior), "shown", "{text}");
        }
    }
    for borrow in [
        "&'a &",
        "&'a &&",
        "&'a *const",
        "&'a pin mut",
        "&'a pin const",
    ] {
        let text = format!("fn f() {{ let x = v as {borrow} prove!{{hidden}}; }}");
        let file = clean(&text);
        assert!(file.regions().is_empty(), "{text}");
        assert_eq!(file.macro_groups().len(), 1, "{text}");
    }
}

#[test]
fn pin_can_name_the_result_path_or_modify_a_borrow() {
    for path in [
        "pin",
        "pin<l>(C) -> dyn T + 'a",
        "pin(C) -> impl U +",
        "*const pin",
        "&'a pin",
        "&'a pin mut M",
        "&pin const pin",
        "crate::pin",
    ] {
        let text = format!(
            "fn f() {{ let x = v as F(A) -> dyn Fn(B) -> {path}!(p) + 'b !(fn phantom() {{}} prove!{{hidden}}) + ![prove!{{live}}]; }}"
        );
        let file = clean(&text);
        assert_eq!(file.macro_groups().len(), 2, "{text}");
        assert_eq!(file.items().len(), 1, "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].interior), "live", "{text}");
    }
}

#[test]
fn a_value_path_qualifier_contains_a_type() {
    for ty in [
        "prove",
        "m<T>",
        "m(T)",
        "q::m<Pair<A,B>>",
        "F(A) -> dyn T + 'a",
    ] {
        let group = "(hidden(,p) fn phantom() {} prove!{fake})";
        for usage in [
            "<@ as Tr>::n::<A>!(q)",
            "<W<@> as Tr>::n!(q)",
            "<(@,U)>::n!(q)",
            "f(<&'a @ as Tr>::n!(q))",
            "|| <@ as Tr>::n!(q)",
            "|x: [T; <@ as Tr>::n!(q)]| x",
            "|| -> W<{ <@>::n!(q) }> {v}",
            "return <@ as Tr>::n!(q)",
            "<<@ as Tr>::A as U>::n!(q)",
        ] {
            let expr = usage.replace('@', &format!("{ty}!{group}"));
            let text = format!("fn f() {{ let y = {expr}; prove!{{real}}; }}");
            let file = clean(&text);
            let ranges: Vec<_> = file
                .macro_groups()
                .iter()
                .map(|g| {
                    let tokens = &file.tokens()[g.clone()];
                    &text[tokens[0].span.start() as usize
                        ..tokens.last().unwrap().span.end() as usize]
                })
                .collect();
            assert_eq!(ranges, [group, "(q)"], "{text}");
            assert_eq!(file.items().len(), 1, "{text}");
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(part(&text, file.regions()[0].interior), "real", "{text}");
        }
    }
}

#[test]
fn casts_to_bound_lists_keep_the_types_in_later_bounds() {
    for bound in [
        "Fn(A) -> @",
        "for<'c> Fn(&'c A) -> @",
        "(Fn() -> @)",
        "Trait<@>",
        "Trait<Item = @>",
    ] {
        for target in ["dyn T + #", "impl T + #", "&'a dyn T + #", "(dyn T + #)"] {
            let ty = target.replace(
                '#',
                &bound.replace('@', "prove!(fn phantom() {} prove!{hidden})"),
            );
            let text = format!("fn f() {{ let y = || -> [T; v as {ty}] {{ prove!{{shown}} }}; }}");
            let file = clean(&text);
            assert_eq!(file.macro_groups().len(), 1, "{text}");
            assert_eq!(file.items().len(), 1, "{text}");
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(part(&text, file.regions()[0].interior), "shown", "{text}");
        }
    }
    for op in ["prove!{live}", "![prove!{live}]", "(prove!{live})"] {
        let text = format!("fn f() {{ let v = x as dyn T + {op}; }}");
        let file = clean(&text);
        assert!(file.macro_groups().is_empty(), "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
    }
}

#[test]
fn the_never_type_ends_a_cast_operand() {
    for ty in [
        "!",
        "&'a pin mut !",
        "fn(A) -> !",
        "F(A) -> !",
        "dyn T + Fn(A) -> !",
    ] {
        for op in ["<", "<<", "|"] {
            let text =
                format!("fn f() {{ let y = |x: [T; v as {ty} {op} prove!{{shown}}]| {{x}}; }}");
            let file = clean(&text);
            assert!(file.macro_groups().is_empty(), "{text}");
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(part(&text, file.regions()[0].interior), "shown", "{text}");
        }
    }

    // Prefix negation still takes an operand, including a qualified path.
    for expr in [
        "!<prove!(hidden) as Tr>::ok",
        "v as ! | !<m<T>!(hidden) as Tr>::ok",
        "v as ! < <m<T>!(hidden) as Tr>::n",
    ] {
        let text = format!("fn f() {{ let v = {expr}; prove!{{shown}}; }}");
        let file = clean(&text);
        assert_eq!(file.macro_groups().len(), 1, "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].interior), "shown", "{text}");
    }
}

#[test]
fn comparisons_after_a_complete_cast_type_do_not_take_later_angles() {
    for ty in [
        "dyn",
        "impl",
        "F(A) -> dyn",
        "dyn F(A) -> impl",
        "&pin mut dyn",
        "!",
        "_",
        "(T)",
        "[T]",
        "fn(A)",
        "W<T>",
        "M!(safe)",
        "F(A) -> dyn T + 'a",
    ] {
        for expr in [
            "v as @ < prove!{shown} >> 1",
            "consume(v as @ < prove!{shown}, b > ![true])",
        ] {
            let text = format!(
                "fn f() {{ let y = || -> [T; {}] {{x}}; }}",
                expr.replace('@', ty)
            );
            let file = clean(&text);
            assert_eq!(
                file.macro_groups().len(),
                usize::from(ty == "M!(safe)"),
                "{text}"
            );
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(part(&text, file.regions()[0].interior), "shown", "{text}");
        }
    }

    // A name can still take arguments, and a type can start with a qualifier.
    for ty in [
        "M<prove!{hidden}>",
        "M::<prove!{hidden}>",
        "dyn M<prove!{hidden}>",
        "impl M<prove!{hidden}>",
        "F(A) -> dyn M<prove!{hidden}>",
        "<prove!{hidden} as Tr>::Name",
        "&'a <prove!{hidden} as Tr>::Name",
        "F() -> <prove!{hidden}>::Name",
    ] {
        let text = format!("fn f() {{ let y = v as {ty}; }}");
        let file = clean(&text);
        assert!(file.regions().is_empty(), "{text}");
        assert_eq!(file.macro_groups().len(), 1, "{text}");
    }
}

#[test]
fn a_trailing_bound_separator_ends_the_type_before_an_operator() {
    for ty in [
        "dyn T +",
        "impl Trait +",
        "fn() -> dyn T +",
        "F(A) -> dyn T + 'a +",
        "F(A) -> dyn Fn(B) -> ! +",
    ] {
        for op in ["|", "<", "<<", "+"] {
            let text = format!("fn f() {{ let y = v as {ty} {op} prove!{{shown}}; }}");
            let file = clean(&text);
            assert!(file.macro_groups().is_empty(), "{text}");
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(part(&text, file.regions()[0].interior), "shown", "{text}");
        }
    }
}

#[test]
fn a_block_statement_can_precede_a_qualified_path_or_closure() {
    for statement in [
        "if ok {}",
        "if ok {} else {}",
        "{}",
        "while ok {}",
        "match x {}",
        "unsafe {}",
        "const {}",
        "loop {break;}",
    ] {
        for body in ["<@ as Tr>::n", "|p: @| p", "|| -> @ { x }"] {
            let expr = body.replace('@', "m<T>!(fn phantom() {} prove!{hidden})");
            let text = format!(
                "fn f() {{ let y = |x: [T; {{ {statement} {expr} }}]| {{ prove!{{shown}} }}; }}"
            );
            let file = clean(&text);
            assert_eq!(file.items().len(), 1, "{text}");
            assert_eq!(file.macro_groups().len(), 1, "{text}");
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(part(&text, file.regions()[0].interior), "shown", "{text}");
        }
    }
    for lhs in [
        "consume({x} < @)",
        "let x = if ok { x } else { y } | @",
        "return unsafe { x } < @",
        "take(S { x } | @)",
    ] {
        let text = format!("fn f() {{ {}; }}", lhs.replace('@', "prove!{shown}"));
        let file = clean(&text);
        assert!(file.macro_groups().is_empty(), "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].interior), "shown", "{text}");
    }
}

#[test]
fn repeated_pin_modifiers_leave_the_result_macro_intact() {
    for access in ["pin mut", "pin const"] {
        let borrows = format!("&'a {access} ").repeat(4096);
        let text =
            format!("fn f() {{ let y = || -> F(A) -> {borrows}! !(p) {{ prove!{{shown}} }}; }}");
        let file = clean(&text);
        assert_eq!(file.macro_groups().len(), 1);
        assert_eq!(file.regions().len(), 1);
        assert_eq!(part(&text, file.regions()[0].interior), "shown");
    }
}

#[test]
fn blocks_used_in_conditions_leave_the_operators_infix() {
    for stmt in [
        "if {x} < @ {}",
        "if ok && unsafe {x} | @ {}",
        "match if ok {x} else {y} < @ { _ => () }",
        "while const {x} << @ {}",
        "for _ in loop {break 1;} | @ {}",
        "const X: U = {x} < @;",
        "return ::m!{safe} < @;",
    ] {
        let text = format!("fn f() {{ {}; }}", stmt.replace('@', "prove!{shown}"));
        let file = clean(&text);
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].interior), "shown", "{text}");
        assert_eq!(
            file.macro_groups().len(),
            usize::from(stmt.contains("{safe}")),
            "{text}"
        );
    }
}

#[test]
fn prove_in_a_pattern_is_a_macro_but_the_guard_and_result_are_expressions() {
    for pattern in [
        "@",
        "Some(@)",
        "S { x: @ }",
        "(S { x: @ }, y)",
        "[S { x: @ }]",
        "S { x: S { y: @ } }",
    ] {
        let pattern = pattern.replace('@', "prove!(fn phantom() {} prove!{fake})");
        for expr in [
            "{ let # = prove!{live}; 0 }",
            "{ if let # = x { prove!{live}; } 0 }",
            "{ for # in xs { prove!{live}; } 0 }",
            "match x { # if prove!{live} => 0, _ => 1 }",
            "match x { _ => {}, # => prove!{live} }",
            "match prove!{live} { # => 1, _ => 0 }",
            "take(|#: T| { prove!{live}; 1 })",
        ] {
            let text = format!(
                "fn f() {{ let y = || -> W<{{ {} }}> {{ v }}; }}",
                expr.replace('#', &pattern)
            );
            let file = clean(&text);
            assert_eq!(file.items().len(), 1, "{text}");
            assert_eq!(file.macro_groups().len(), 1, "{text}");
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(part(&text, file.regions()[0].interior), "live", "{text}");
        }
    }
}

#[test]
fn proofs_remain_visible_in_expressions_nested_in_patterns_and_match_arms() {
    for expr in [
        "match x { P::<{prove!{live}}> => 1, _ => 0 }",
        "match x { P::<[T; prove!{live}]> => 1, _ => 0 }",
        "match x { x if ok => f(1, prove!{live}), _ => 0 }",
        "match x { _ => if b {1} else if prove!{live} {2} else {3} }",
        "match x { _ => |a,b| prove!{live} }",
        "match x { _ => S { x: prove!{live} } }",
        "match if ok {prove!{live}; v} else {w} { _ => 0 }",
        "{let s = S { x: prove!{live} }; 0}",
    ] {
        let text = format!("fn f() {{ let y = |x: [T; {expr}]| {{ x }}; }}");
        let file = clean(&text);
        assert!(file.macro_groups().is_empty(), "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].interior), "live", "{text}");
    }
}

#[test]
fn a_braced_macro_in_a_match_arm_can_be_the_left_operand() {
    for op in ["<", "<<", "|"] {
        let text =
            format!("fn f() {{ match x {{ a => q::m!{{p}} {op} prove!{{shown}}, _ => 0 }} }}");
        let file = clean(&text);
        assert_eq!(file.macro_groups().len(), 1, "{text}");
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].interior), "shown", "{text}");
    }

    // At statement level the same call may end without a semicolon.
    let text = "fn f() { q::m!{p} <prove!(hidden) as Tr>::n; }";
    let file = clean(text);
    assert_eq!(file.macro_groups().len(), 2);
    assert!(file.regions().is_empty());
}

#[test]
fn a_closure_body_precedes_the_match_arms() {
    for subject in [
        "|| -> () { prove!{inside}; }",
        "move |x| -> M<T>!(ty) { prove!{inside}; x }",
        "async move || -> [T; 2] { prove!{inside}; xs }",
        "|| ensures {goal} { prove!{inside}; v }",
        "(|| -> T { prove!{inside}; v })",
        "|| { prove!{inside}; v }",
    ] {
        let text = format!(
            "fn f() {{ match {subject} {{ prove!(fn fake() {{}}) => prove!{{arm}}, c => c() }} }}"
        );
        let file = clean(&text);
        assert_eq!(file.items().len(), 1, "{text}");
        let mut proofs = Vec::new();
        for r in file.regions() {
            assert_eq!(part(&text, r.owner), "f");
            if r.kind == RegionKind::Proof {
                proofs.push(part(&text, r.interior));
            }
        }
        assert_eq!(proofs, ["inside", "arm"], "{text}");
        assert_eq!(
            file.regions().len(),
            2 + usize::from(subject.contains("ensures"))
        );
        let last = file.macro_groups().last().unwrap().clone();
        assert_eq!(
            file.tokens()[last]
                .iter()
                .map(|t| part(&text, t.span))
                .collect::<String>(),
            "(fn fake() {})"
        );
    }
}

#[test]
fn a_typed_closure_can_be_the_left_operand_of_a_condition() {
    for context in [
        "if @ {}",
        "while @ {}",
        "for _ in @ {}",
        "match @ { _ => () }",
    ] {
        for op in ["<", "<<", "|"] {
            let value = format!("|| -> M<T>!(ty) {{ v }} {op} prove!{{right}}");
            let text = format!("fn f() {{ {} }}", context.replace('@', &value));
            let file = clean(&text);
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(part(&text, file.regions()[0].interior), "right");
            assert_eq!(file.macro_groups().len(), 1, "{text}");
        }
    }
}

#[test]
fn a_level_predicate_does_not_consume_the_function_body() {
    for bound in [
        "{ m + 1 }",
        "(m + 1)",
        "m + 1",
        "{ m } + { 1 }",
        "{ { m } + 1 }",
        "if flag { m } else { n }",
        "match level { _ => m }",
    ] {
        let text = format!(
            "fn f<level l, level m, level n>() where n >= 1, l >= {bound}, logic l
                requires {{pre}} ensures {{post}} {{ prove!{{shown}}; }}
             fn tail() ensures {{later}} {{}}"
        );
        let file = clean(&text);
        assert_eq!(file.items().len(), 2, "{text}");
        assert_eq!(
            part(&text, file.items()[0].body.unwrap()),
            "{ prove!{shown}; }",
            "{text}"
        );
        assert_eq!(
            file.regions()
                .iter()
                .map(|r| (part(&text, r.owner), part(&text, r.interior)))
                .collect::<Vec<_>>(),
            [
                ("f", "pre"),
                ("f", "post"),
                ("f", "shown"),
                ("tail", "later")
            ]
        );
    }
}

#[test]
fn a_level_predicate_preserves_the_declaration_around_it() {
    for (prefix, body, kind) in [
        ("struct S<level l>", "{ x: u8 }", ItemKind::Struct),
        ("impl<level l> S<l>", "{ fn value() {} }", ItemKind::Impl),
        ("enum E<level l>", "{ V }", ItemKind::Enum),
        ("trait T<level l>", "{ fn f(); }", ItemKind::Trait),
        ("fn f<level l>()", "{ work() }", ItemKind::Function),
    ] {
        let text = format!("{prefix} where l /* lower */ >= {{ 1 }} {body}");
        let file = clean(&text);
        let item = &file.items()[0];
        assert_eq!(item.kind, kind);
        assert_eq!(part(&text, item.body.unwrap()), body, "{text}");
    }

    let text = "trait T { fn f<level l>() where l >= { 1 }, logic l; fn next(); }";
    let file = clean(text);
    assert_eq!(file.items().len(), 3);
    assert!(file.items()[1..].iter().all(|i| i.body.is_none()));
}

#[test]
fn the_end_of_a_level_expression_is_not_a_clause() {
    for bound in [
        "spec",
        "always",
        "x.spec",
        "x::always",
        "<T as Trait>::spec",
        "break",
        "break 'outer",
        "return S { field: 1 }",
        "return { 0 } logic l",
        "break name::S { field: 1 }",
        "0..",
        "x as W<T>",
        "x as !",
        "move |a, b| -> W<A, B> { a }",
        "if let S { n } = x { n } else { 0 }",
        "for S { x } in xs {}",
        "match || -> () { x } { _ => n }",
        "match (x < y) { _ => n }",
    ] {
        let text = format!("fn f<level l>() where l >= {bound} {{ prove!{{live}}; }}");
        let file = clean(&text);
        assert_eq!(file.items().len(), 1);
        assert_eq!(
            part(&text, file.items()[0].body.unwrap()),
            "{ prove!{live}; }",
            "{text}"
        );
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(part(&text, file.regions()[0].interior), "live", "{text}");
    }

    for bound in ["y?", "x as dyn X +", "max(l, 1)", "spec", "|| spec"] {
        let text = format!("fn f<level l>() where l >= {bound} requires {{pre}} {{}}");
        let file = clean(&text);
        assert_eq!(part(&text, file.items()[0].body.unwrap()), "{}", "{text}");
        assert_eq!(file.regions().len(), 1);
        assert_eq!(file.regions()[0].kind, RegionKind::Requires);
    }
}

#[test]
fn a_closure_in_a_level_bound_retains_its_contract_and_ownership() {
    for bound in [
        "|| -> T ensures {post} { prove!{inside}; x }",
        "match || requires {post} { prove!{inside}; m } { _ => n }",
        "max(1, |a, b| -> T requires {post} { prove!{inside}; a })",
        "{ let v = || ensures {post} { prove!{inside}; 1 }; v() }",
    ] {
        let text = format!(
            "fn outer() {{ fn f<level l>() where l >= {bound} requires {{pre}} {{ prove!{{shown}}; }} prove!{{later}}; }}"
        );
        let file = clean(&text);
        assert_eq!(file.items().len(), 2, "{text}");
        assert_eq!(
            part(&text, file.items()[1].body.unwrap()),
            "{ prove!{shown}; }",
            "{text}"
        );
        let actual: Vec<_> = file
            .regions()
            .iter()
            .map(|r| (part(&text, r.owner), part(&text, r.interior)))
            .collect();
        assert_eq!(
            actual,
            [
                ("f", "post"),
                ("f", "inside"),
                ("f", "pre"),
                ("f", "shown"),
                ("outer", "later")
            ],
            "{text}"
        );
    }
}

#[test]
fn a_cast_macro_group_in_a_level_bound_precedes_the_real_body() {
    for ty in ["M", "W<T>", "prove", "F(A) -> B", "F(A) -> [T; 2]"] {
        for group in ["{hidden}", "(hidden)", "[hidden]"] {
            let text = format!(
                "fn f<level l>() where l >= x as {ty}!{group} ensures {{post}} {{ prove!{{live}}; }}"
            );
            let file = clean(&text);
            assert_eq!(file.macro_groups().len(), 1, "{text}");
            let opaque = &file.tokens()[file.macro_groups()[0].clone()];
            assert_eq!(
                opaque
                    .iter()
                    .map(|t| part(&text, t.span))
                    .collect::<String>(),
                group,
                "{text}"
            );
            assert_eq!(
                part(&text, file.items()[0].body.unwrap()),
                "{ prove!{live}; }",
                "{text}"
            );
            assert_eq!(
                file.regions().iter().map(|r| r.kind).collect::<Vec<_>>(),
                [RegionKind::Ensures, RegionKind::Proof],
                "{text}"
            );
        }
    }
}

#[test]
fn a_jump_value_can_contain_a_record_inside_a_condition() {
    for value in [
        "return X::<T> { y: 1 }",
        "break 'outer <T as Tr>::X { y: 1 }",
        "return ::X { y: 1 }",
        "return 1 + X { y: 1 }",
        "return 0.. spec { y: 1 }",
        "break &X { y: 1 }",
        "return X::<T>::Y { y: 1 }",
        "return x as T",
        "return (x)",
        "return true",
        "return x.y",
        "return if ok { 0 } else { 1 }",
    ] {
        let matched = format!("match {value} {{ _ => n }}");
        for bound in [value, &matched] {
            let text = format!(
                "fn f<level l>() where l >= {bound} requires {{pre}} {{ prove!{{live}}; }}"
            );
            let file = clean(&text);
            assert_eq!(
                part(&text, file.items()[0].body.unwrap()),
                "{ prove!{live}; }",
                "{text}"
            );
            assert_eq!(
                file.regions().iter().map(|r| r.kind).collect::<Vec<_>>(),
                [RegionKind::Requires, RegionKind::Proof],
                "{text}"
            );
        }
    }
}

#[test]
fn a_condition_can_omit_an_operand_or_end_in_a_contextual_name() {
    for value in [
        "0..",
        "0..=",
        "..",
        "..=",
        "break",
        "break 'outer",
        "finally",
        "x.finally",
        "x::finally",
        "x as finally",
        "do {1} finally {2}",
    ] {
        for bound in [
            value.to_string(),
            format!("match {value} {{ prove!(hidden) => n }}"),
            format!("if {value} {{1}} else {{2}}"),
        ] {
            let text = format!("fn f<level l>() where l >= {bound} {{ prove!{{live}}; }}");
            let file = clean(&text);
            assert_eq!(
                part(&text, file.items()[0].body.unwrap()),
                "{ prove!{live}; }",
                "{text}"
            );
            assert_eq!(
                file.macro_groups().len(),
                usize::from(bound.starts_with("match")),
                "{text}"
            );
            assert_eq!(file.regions().len(), 1, "{text}");
            assert_eq!(part(&text, file.regions()[0].interior), "live", "{text}");
        }
    }
}

#[test]
fn contextual_names_and_binders_belong_to_the_cast_before_a_level_operand() {
    for ty in [
        "dyn logic",
        "impl logic",
        "dyn T + logic",
        "dyn spec",
        "dyn always",
        "dyn canceled",
        "dyn total_if",
        "dyn panics_only_if",
        "dyn T + for<'a> Tr<'a>",
        "impl ?for<'a> spec<'a>",
        "F(A) -> dyn logic<T>",
    ] {
        for operand in ["{ 1 }", "prove!{inside}", "|| -> T { prove!{inside}; x }"] {
            let text = format!(
                "fn f<level l>() where l >= x as {ty} /* tail */ && {operand} ensures {{post}} {{ prove!{{live}}; }}"
            );
            let file = clean(&text);
            assert!(file.macro_groups().is_empty(), "{text}");
            assert_eq!(
                part(&text, file.items()[0].body.unwrap()),
                "{ prove!{live}; }",
                "{text}"
            );
            let actual: Vec<_> = file
                .regions()
                .iter()
                .map(|r| (r.kind, part(&text, r.interior)))
                .collect();
            let mut expected = vec![(RegionKind::Ensures, "post"), (RegionKind::Proof, "live")];
            if operand.contains("inside") {
                expected.insert(0, (RegionKind::Proof, "inside"));
            }
            assert_eq!(actual, expected, "{text}");
        }
    }
}

#[test]
fn a_predicate_or_type_can_end_with_a_clause_word() {
    for bound in [
        "m logic spec",
        "{ m } /* next */ logic always",
        "n, logic total_if",
        "n as &'a spec",
        "n as dyn ?always",
        "n as dyn for<'a> spec",
    ] {
        let text = format!("fn f<level l>() where l >= {bound} {{ prove!{{live}}; }}");
        let file = clean(&text);
        assert_eq!(
            part(&text, file.items()[0].body.unwrap()),
            "{ prove!{live}; }",
            "{text}"
        );
        assert_eq!(file.regions().len(), 1, "{text}");
        assert_eq!(file.regions()[0].kind, RegionKind::Proof);
    }
}

#[test]
fn a_complete_level_bound_leaves_real_clauses_for_its_declaration() {
    for clause in [
        "requires {pre}",
        "ensures {post}",
        "spec {goal}",
        "always label {p}",
        "for \"id\" {x}",
        "for 'z' {x}",
    ] {
        for ty in ["dyn X", "dyn X +", "dyn for<'a> Tr<'a>", "T"] {
            let text =
                format!("fn f<level l>() where l >= v as {ty} {clause} {{ prove!{{live}}; }}");
            let file = clean(&text);
            assert_eq!(
                part(&text, file.items()[0].body.unwrap()),
                "{ prove!{live}; }",
                "{text}"
            );
            assert_eq!(file.regions().len(), 2, "{text}");
            assert_eq!(
                part(&text, file.regions()[0].keyword),
                clause.split_whitespace().next().unwrap()
            );
            assert_eq!(file.regions()[1].kind, RegionKind::Proof);
        }
    }
}

#[test]
fn logic_predicates_cannot_supply_a_clause_keyword_or_label() {
    for where_list in [
        "l >= 1 logic spec",
        "l >= {m}, logic always",
        "l >= k, logic l logic total_if",
        "l >= {k} logic l logic spec",
        "l >= m, T: Trait logic spec",
        "l >= m, T: Some<A, B> logic spec",
        "l >= m, T: Foo(A) -> Y logic spec",
    ] {
        for clause in ["", "spec {goal}", "always {goal}", "spec always {goal}"] {
            let text = format!("fn f<level l>() where {where_list} {clause} {{ prove!{{live}}; }}");
            let file = clean(&text);
            assert_eq!(
                part(&text, file.items()[0].body.unwrap()),
                "{ prove!{live}; }",
                "{text}"
            );
            assert_eq!(
                file.regions().len(),
                if clause.is_empty() { 1 } else { 2 },
                "{text}"
            );
            if !clause.is_empty() {
                let r = &file.regions()[0];
                assert_eq!(
                    r.keyword.start() as usize,
                    text.rfind(clause).unwrap(),
                    "{text}"
                );
                assert_eq!(
                    r.name.map(|name| part(&text, name)),
                    clause.starts_with("spec always").then_some("always")
                );
            }
        }
    }
}

#[test]
fn an_empty_bound_list_leaves_both_the_keyword_and_label() {
    for bound in ["T:", "T: X +"] {
        let text = format!(
            "fn f<level l, T>() where l >= m, {bound} always spec {{goal}} {{ prove!{{shown}}; }}"
        );
        let file = clean(&text);
        assert_eq!(file.regions().len(), 2, "{text}");
        let clause = &file.regions()[0];
        assert_eq!(clause.kind, RegionKind::Always);
        assert_eq!(part(&text, clause.name.unwrap()), "spec");
    }
}

#[test]
fn a_typed_closure_can_end_its_bounds_before_a_named_clause() {
    for ty in [
        "dyn",
        "impl",
        "dyn T +",
        "impl Trait +",
        "F(X) -> dyn T +",
        "dyn T + ?spec",
        "dyn T + for<'a> spec<'a>",
        "&'a spec",
    ] {
        let closure =
            format!("|| -> {ty} /* result */ requires* spec {{pre}} {{ prove!{{inner}}; x }}");
        for (prefix, suffix, body) in [
            ("fn f() { match ", " { _ => n } }", None),
            (
                "fn f<level l>() where l >= ",
                " ensures {post} { prove!{outer}; }",
                Some("{ prove!{outer}; }"),
            ),
        ] {
            let text = format!("{prefix}{closure}{suffix}");
            let file = clean(&text);
            assert_eq!(file.items().len(), 1, "{text}");
            assert_eq!(
                part(&text, file.items()[0].body.unwrap()),
                body.unwrap_or(&text["fn f() ".len()..]),
                "{text}"
            );
            assert!(file.macro_groups().is_empty(), "{text}");
            let mut expected = vec![(RegionKind::Requires, "pre"), (RegionKind::Proof, "inner")];
            if body.is_some() {
                expected.extend([(RegionKind::Ensures, "post"), (RegionKind::Proof, "outer")]);
            }
            let actual: Vec<_> = file
                .regions()
                .iter()
                .map(|r| {
                    assert_eq!(part(&text, r.owner), "f");
                    (r.kind, part(&text, r.interior))
                })
                .collect();
            assert_eq!(actual, expected, "{text}");
            let first = &file.regions()[0];
            assert_eq!(part(&text, first.keyword), "requires");
            assert!(first.starred);
            assert_eq!(first.name.map(|span| part(&text, span)), Some("spec"));
        }
    }
}

#[test]
fn contextual_clauses_after_empty_result_bounds_keep_their_names() {
    for ty in ["dyn", "impl", "dyn T +", "impl T +"] {
        for prefix in [
            "fn f() { match || -> ",
            "fn f<level l, T>() where l >= { n }, T: F(X) -> ",
        ] {
            let suffix = if prefix.contains("match") {
                " { _ => n } }"
            } else {
                ""
            };
            let text = format!("{prefix}{ty} always spec {{goal}} {{ prove!{{shown}}; }}{suffix}");
            let file = clean(&text);
            let [clause, proof] = file.regions() else {
                panic!("{text} {:?}", file.regions())
            };
            assert_eq!(clause.kind, RegionKind::Always, "{text}");
            assert_eq!(part(&text, clause.name.unwrap()), "spec");
            assert_eq!(part(&text, clause.interior), "goal");
            assert_eq!(proof.kind, RegionKind::Proof);
            assert_eq!(part(&text, proof.interior), "shown");
        }
    }
}

#[test]
fn nested_bound_separators_differ_from_addition_after_a_cast() {
    for ty in [
        "dyn",
        "F(A) -> impl",
        "dyn F(A) -> dyn T + +",
        "F(A) -> impl G(B) -> dyn T + +",
        "F(A) -> dyn G(B) -> H(C) -> impl T + /* outer */ +",
        "F(A) -> impl G(B) -> dyn H(C) -> impl T + + +",
        "F(A) -> impl G(B) -> dyn +",
    ] {
        for rhs in ["", " + { prove!{rhs}; x }", " + || -> T { prove!{rhs}; x }"] {
            let text = format!(
                "fn f<level l>() where l >= v as {ty}{rhs} requires {{pre}} {{ prove!{{outer}}; }}"
            );
            let file = clean(&text);
            assert_eq!(
                part(&text, file.items()[0].body.unwrap()),
                "{ prove!{outer}; }",
                "{text}"
            );
            let actual: Vec<_> = file
                .regions()
                .iter()
                .map(|r| (r.kind, part(&text, r.interior)))
                .collect();
            let mut expected = vec![(RegionKind::Requires, "pre"), (RegionKind::Proof, "outer")];
            if !rhs.is_empty() {
                expected.insert(0, (RegionKind::Proof, "rhs"));
            }
            assert_eq!(actual, expected, "{text}");
        }
    }
}

#[test]
fn empty_trait_bounds_leave_comparisons_in_the_level_expression() {
    for ty in ["dyn", "impl", "dyn Fn(A) -> impl", "F(A) -> dyn", "dyn X +"] {
        for expr in [
            "n as @ < prove!{rhs} >> 1",
            "g(n as @ < a, b > ![prove!{rhs}])",
            "g(n as @ < a, b > !{prove!{rhs}; true})",
        ] {
            let text = format!(
                "fn f<level l>() where l >= {} ensures {{goal}} {{ prove!{{tail}}; }}",
                expr.replace('@', ty)
            );
            let file = clean(&text);
            assert!(file.macro_groups().is_empty(), "{text}");
            let actual: Vec<_> = file
                .regions()
                .iter()
                .map(|r| (r.kind, part(&text, r.interior)))
                .collect();
            assert_eq!(
                actual,
                [
                    (RegionKind::Proof, "rhs"),
                    (RegionKind::Ensures, "goal"),
                    (RegionKind::Proof, "tail")
                ],
                "{text}"
            );
        }
    }
}
