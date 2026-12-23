use rattle_tools_core::{
    Diagnostic, DiagnosticCause as Cause, Limits, RegionKind, Span, check_bodies, parse_rattle,
};

const BASE: &str = include_str!("../../../fixtures/m1/a/src/lib.rt");

fn extra(s: &str) -> Vec<Diagnostic> {
    let limits = Limits::default();
    let file = parse_rattle(s, limits);
    assert_eq!(file.diagnostics(), [], "{s}");
    check_bodies(s, &file, limits)
}

#[test]
fn broken_first_argument() {
    assert_eq!(extra(BASE), []);
    let s = BASE.replacen("x.score()", "", 1);
    let file = parse_rattle(&s, Limits::default());
    assert_eq!(file.diagnostics(), []);
    let found = check_bodies(&s, &file, Limits::default());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].code, "syntax.expectedExpression");
    assert_eq!(found[0].span, Span::checked(&s, 634, 635).unwrap());
    assert_eq!(&s[634..635], ",");

    let name = Span::checked(&s, 676, 679).unwrap();
    assert_eq!(&s[676..679], "max");
    assert!(file.items().iter().any(|i| i.name == name && !i.damaged));
    let region = file
        .regions()
        .iter()
        .find(|r| r.owner == name && r.kind == RegionKind::Ensures)
        .unwrap();
    assert!(!region.damaged);
    assert_eq!(region.interior, Span::checked(&s, 713, 742).unwrap());
    assert_eq!(&s[731..737], "larger");
}

#[test]
fn bounded_recovery() {
    std::thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(|| {
            for suffix in ["f(\"unterminated", "fn broken {}", "f([a);", "let a = g(,"] {
                let text = format!("fn ok() ensures {{ specs.x }} {{}} fn bad() {{ {suffix} }}");
                let file = parse_rattle(&text, Limits::default());
                assert!(
                    file.diagnostics()
                        .iter()
                        .any(|d| d.code.starts_with("syntax.")),
                    "{suffix}"
                );
                let _ = check_bodies(&text, &file, Limits::default());
                let earlier = &file.regions()[0];
                assert!(!earlier.damaged);
                assert_eq!(earlier.owner, Span::checked(&text, 3, 5).unwrap());
            }
            let text = format!(
                "fn f(){{{},x{}}}",
                "g(".repeat(100_000),
                ")".repeat(100_000)
            );
            let high = Limits {
                max_nesting: 100_001,
                ..Limits::default()
            };
            let file = parse_rattle(&text, high);
            assert!(file.diagnostics().is_empty());
            let only = check_bodies(&text, &file, high);
            assert_eq!(only.len(), 1);
            assert_eq!(only[0].code, "syntax.expectedExpression");
            let refused = check_bodies(&text, &file, Limits::default());
            assert_eq!(refused.len(), 1);
            assert_eq!(refused[0].cause, Cause::NestingLimit);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn gaps_in_nested_calls_belong_to_their_own_list() {
    for callee in [
        "path::fun",
        "x.method",
        "m::<Pair<A,B>>",
        "table[i]",
        "make()",
        "v?",
        "pair.0",
        "get!()",
    ] {
        let s = format!("fn body() {{ {callee}(/* 🦀 */, a, // comment\r\n , nested(, b),); }}");
        let expected = ["/* 🦀 */", "\r\n ", "nested("].map(|before| {
            let at = s.find(before).unwrap() + before.len();
            Span::checked(&s, at, at + 1).unwrap()
        });
        let findings = extra(&s);
        assert!(
            findings
                .iter()
                .all(|d| d.code == "syntax.expectedExpression")
        );
        assert_eq!(
            findings.iter().map(|d| d.span).collect::<Vec<_>>(),
            expected,
            "{s}"
        );
    }
}

#[test]
fn no_gaps_in_empty_or_trailing_lists_or_opaque_groups() {
    let source = r#"
        fn f() ensures { specs.a(, x) } {
            m! { f(, a); m!([x,,y]) }
            macro_rules! helper { () => { hidden(, x) } }
            output("foo(,y)", '(', g(/**/), [a, b], (c, d), |v,| v,);
            g(m![a(,,)], prove! { q(,) }, /* trailing */);
            return (x, y);
        }
    "#;
    assert_eq!(extra(source), []);
}

#[test]
fn nested_functions_are_checked_once_in_source_order() {
    let s =
        "fn outer() { run({ fn inner() ensures { h(,a) } { g(,i); } a },, z); } fn end(){ y(,); }";
    let findings = extra(s);
    let at = findings
        .iter()
        .map(|d| d.span.start() as usize)
        .collect::<Vec<_>>();
    assert_eq!(
        at,
        [
            s.find(",i").unwrap(),
            s.find(", z").unwrap(),
            s.find(",)").unwrap()
        ]
    );
}

#[test]
fn only_call_lists_own_argument_gaps() {
    for context in [
        "return", "break", "if", "while", "for", "match", "in", "let", "x >", "x >>", "=", "",
    ] {
        let s = format!("fn f() {{ {context} (,x); }}");
        // Recovery does not diagnose tuple syntax or guess at a callee.
        assert_eq!(extra(&s), [], "{s}");
    }
}

#[test]
fn wrong_closer_does_not_consume_the_following_call() {
    let s = "fn f(){ g(],x); h(, y); } fn next() {}";
    let found = extra(s);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].cause, Cause::UnbalancedGroup);
    assert_eq!(found[0].span.start() as usize, s.find(']').unwrap());
    assert_eq!(found[1].span.start() as usize, s.find(", y").unwrap());
}

#[test]
fn incompatible_source_and_reduced_budgets_are_explicit() {
    let s = "fn f(){fn child(){ g(,x); }}";
    let file = parse_rattle(s, Limits::default());
    let other = check_bodies("🦀", &file, Limits::default());
    assert_eq!(other.len(), 1);
    assert_eq!(other[0].code, "scope.unsupported");
    assert_eq!(other[0].span, Span::checked("🦀", 0, 0).unwrap());
    for (limits, cause) in [
        (
            Limits {
                max_tokens: 4,
                ..Limits::default()
            },
            Cause::TokenLimit,
        ),
        (
            Limits {
                max_nesting: 2,
                ..Limits::default()
            },
            Cause::NestingLimit,
        ),
    ] {
        let only = check_bodies(s, &file, limits);
        assert_eq!(only.len(), 1);
        assert_eq!(only[0].code, "resource.limit");
        assert_eq!(only[0].cause, cause);
    }
    let exact = Limits {
        max_tokens: file.tokens().len() - 1,
        max_nesting: 3,
    };
    assert_eq!(
        check_bodies(s, &file, exact)[0].code,
        "syntax.expectedExpression"
    );
}

#[test]
fn hints_are_not_calls_and_negated_arrays_are_expressions() {
    for hint in ["#[allow(tool(,x))]", "# ! [ rattlefmt::hint(,,) ]"] {
        let s = format!("fn f() {{ {hint} let a = ![m(,x)]; }}");
        let found = extra(&s);
        assert_eq!(found.len(), 1, "{s} {found:?}");
        assert_eq!(found[0].span.start() as usize, s.rfind(',').unwrap());
    }
}

fn one_gap(source: &str, before: &str) {
    let at = source.find(before).unwrap() + before.len();
    assert_eq!(&source[at..at + 1], ",");
    let found = extra(source);
    assert_eq!(found.len(), 1, "{source} {found:?}");
    assert_eq!(found[0].cause, Cause::ExpectedExpression, "{source}");
    assert_eq!(
        found[0].span,
        Span::checked(source, at, at + 1).unwrap(),
        "{source}"
    );
    let mut repaired = source.to_string();
    repaired.insert(at, '0');
    assert_eq!(extra(&repaired), [], "{repaired}");
}

#[test]
fn explicit_type_arguments_keep_the_macro_payload_out_of_the_call_list() {
    for name in ["m::<T>", "m::<Pair<A,B>>", "a::m::<u8>"] {
        for payload in ["(hidden(,x))", "[hidden(,x)]", "{hidden(,x)}"] {
            let source = format!("fn f() {{ let v = {name}!{payload}; seen(,y); }}");
            one_gap(&source, "seen(");
        }
    }
}

#[test]
fn closure_type_groups_hide_only_the_macro_payload() {
    for closure in [
        "|x: (m::<T>!(hidden(,x)), T)| {x}",
        "|| -> [m!(hidden(,x)); 2] { x }",
        "|| -> W<{ m::<T>![hidden(,x)] }> { x }",
    ] {
        let source = format!("fn f() {{ let y = {closure}; seen(,y); }}");
        one_gap(&source, "seen(");
    }
}

#[test]
fn level_predicates_leave_the_real_function_body_visible() {
    for predicate in [
        "{ m + 1 }",
        "v as W<T>!{hidden}",
        "x as dyn logic && { 1 }",
        "|| -> dyn T + requires {p} { x }",
    ] {
        let source = format!(
            "fn f<level l>() where l >= {predicate} ensures {{q}} {{ call(,x); prove!{{live}}; }}"
        );
        one_gap(&source, "call(");
    }
}

#[test]
fn a_comparison_and_negation_still_expose_live_calls() {
    for source in [
        "fn f() { i > ![call(,x)]; }",
        "fn f() { g(x as dyn < a, b > ![call(,x)]); }",
        "fn f() { let k = || -> [T; g(x as dyn < a, b > ![call(,x)])] { x }; }",
    ] {
        one_gap(source, "call(");
    }
}

#[test]
fn joint_angle_tokens_end_type_arguments_before_the_next_comma() {
    for expression in [
        "f::<T>==a",
        "f::<T>>=a",
        "f::<T>=a",
        "f::<A<T>>==a",
        "other::m::<Wrapper<T>>=a",
        "<T as V>::g::<A<B<C>>>=a",
    ] {
        let source = format!("fn f() {{ foo({expression},,b); }}");
        one_gap(&source, "a,");
        let later = format!("fn f() {{ foo({expression}, g::<T>(,b)); }}");
        one_gap(&later, "g::<T>(");
    }
}

#[test]
fn a_joint_comparison_or_assignment_does_not_make_a_tuple_a_call() {
    for expression in [
        "f::<T>>",
        "f::<T>>=",
        "f::<T>=",
        "f::<A<T>>=",
        "f::<T>==",
        "v >=",
    ] {
        let source = format!("fn f() {{ foo({expression}(,x),,b); }}");
        // Only the missing argument in foo is a call-list error.
        one_gap(&source, "x),");
    }
}

#[test]
fn an_operator_after_type_arguments_cannot_hide_a_later_statement() {
    for expression in ["f::<T>==a", "m::<A<T>>=a", "v::<T>>=a"] {
        let source = format!("fn f() {{ let _ = {expression}; g::<T>(,b); }}");
        one_gap(&source, "g::<T>(");
    }
}
