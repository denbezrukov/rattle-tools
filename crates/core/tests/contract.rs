use rattle_tools_core::{
    Analysis, FileId, FileInput, FilePosition, Limits, Location, Lookup, PairInput, Pass, Span,
    TargetId, Unavailable, analyze,
};

const CALLER: &str = include_str!("../../../fixtures/m1/a/src/lib.rt");
const SPEC: &str = include_str!("../../../fixtures/m1/a/specs/Lib.antt");
const TARGET: TargetId = TargetId(9);
const A: FileId = FileId(7);
const B: FileId = FileId(3);

fn input(caller: &str, provider: &str) -> PairInput {
    PairInput::new(
        TARGET,
        FileInput::available(A, caller),
        FileInput::available(B, provider),
    )
    .unwrap()
}

fn run(caller: &str, provider: &str) -> Analysis {
    analyze(&input(caller, provider), Limits::default())
}

fn at(byte: u32) -> FilePosition {
    FilePosition {
        target: TARGET,
        file: A,
        byte,
    }
}

fn jump(src: &str, start: usize, end: usize) -> Lookup {
    Lookup::Exact(Location {
        file: B,
        span: Span::checked(src, start, end).unwrap(),
    })
}

fn suggestions(analysis: &Analysis, byte: u32) -> Vec<String> {
    analysis
        .complete(at(byte))
        .value
        .into_iter()
        .map(|s| s.name)
        .collect()
}

#[test]
fn live_contract() {
    // Measured independently in docs/research/navigation.csv.
    let base = run(CALLER, SPEC);
    assert!(base.coverage().is_complete());
    assert!(base.diagnostics().is_empty());
    assert_eq!(&SPEC[161..167], &SPEC[190..196]);
    for start in [376, 740] {
        for byte in start - 6..=start + 6 {
            let answer = base.definition(at(byte));
            assert_eq!(answer.coverage, *base.coverage());
            if (start..start + 6).contains(&byte) {
                assert_eq!(answer.value, jump(SPEC, 161, 167));
                assert_ne!(answer.value, jump(SPEC, 190, 196));
            } else {
                assert_eq!(answer.value, Lookup::NoSite);
            }
        }
        assert_eq!(suggestions(&base, start), ["larger"]);
        assert_eq!(suggestions(&base, start + 6), ["larger"]);
        assert!(suggestions(&base, start - 1).is_empty());
    }

    let mut dot = CALLER.to_owned();
    dot.drain(740..751);
    assert_eq!(&dot[734..741], "specs.}");
    let editing = run(&dot, SPEC);
    let list = editing.complete(at(740));
    assert_eq!(list.value.len(), 1);
    assert_eq!(list.value[0].name, "larger");
    assert_eq!(
        list.value[0].replacement,
        Span::checked(&dot, 740, 740).unwrap()
    );
    assert_eq!(editing.definition(at(740)).value, Lookup::NoSite);
    assert!(suggestions(&editing, 741).is_empty());

    let short = &SPEC[..150];
    let removed = run(CALLER, short);
    assert!(removed.coverage().is_complete());
    assert_eq!(removed.diagnostics().len(), 2);
    for (issue, byte) in removed.diagnostics().iter().zip([376, 740]) {
        assert_eq!(issue.file, A);
        assert_eq!(issue.origin, Pass::References);
        assert_eq!(issue.diagnostic.code, "spec.missingMember");
        assert_eq!(
            issue.diagnostic.span,
            Span::checked(CALLER, byte, byte + 6).unwrap()
        );
        assert_eq!(removed.definition(at(byte as u32)).value, Lookup::Absent);
    }
    assert!(suggestions(&run(&dot, short), 740).is_empty());
}

#[test]
fn moved_renamed_and_broken() {
    let mut spec = SPEC.to_owned();
    spec.insert_str(150, "-- note\n");
    let mut moved = CALLER.to_owned();
    moved.insert_str(630, "let _spare: u64 = 0; ");
    let shifted = run(&moved, &spec);
    for byte in [376, 761] {
        assert_eq!(shifted.definition(at(byte)).value, jump(&spec, 169, 175));
    }
    let mut broken = CALLER.to_owned();
    broken.drain(634..643);
    let after = run(&broken, SPEC);
    let [error] = after.diagnostics() else {
        panic!("expected one call error")
    };
    assert_eq!(
        (error.file, error.origin, error.diagnostic.code),
        (A, Pass::Bodies, "syntax.expectedExpression")
    );
    assert_eq!(
        error.diagnostic.span,
        Span::checked(&broken, 634, 635).unwrap()
    );
    assert_eq!(after.definition(at(731)).value, jump(SPEC, 161, 167));

    let alt = SPEC.replace("larger", "greater");
    let renamed = run(&CALLER.replace("larger", "greater"), &alt);
    for byte in [376, 741] {
        assert_eq!(renamed.definition(at(byte)).value, jump(&alt, 161, 168));
        assert_eq!(suggestions(&renamed, byte), ["greater"]);
    }
}

#[test]
fn unavailable_input_is_independent_of_syntax() {
    let caller = FileInput::available(A, CALLER.replacen("x.score()", "", 1));
    let provider = FileInput::unavailable(B, Unavailable::Denied);
    let pair = PairInput::new(TARGET, caller, provider).unwrap();
    let result = analyze(&pair, Limits::default());
    let answer = result.definition(at(731));
    assert_eq!(answer.value, Lookup::Unknown);
    assert!(!answer.coverage.is_complete());
    assert_eq!(answer.coverage.unavailable(B), Some(Unavailable::Denied));
    assert!(suggestions(&result, 731).is_empty());
    assert_eq!(result.diagnostics().len(), 2);
    for (id, code) in [(B, "scope.unavailable"), (A, "syntax.expectedExpression")] {
        assert!(
            result
                .diagnostics()
                .iter()
                .any(|e| e.file == id && e.diagnostic.code == code)
        );
    }
}

#[test]
fn visible_names_and_uncertainty() {
    let src = "fn f() requires { specs.x specs.y } {}";
    let x = src.find(".x").unwrap() as u32 + 1;
    let y = src.find(".y").unwrap() as u32 + 1;
    let damaged_equation = "pub x : T\nx = (\n";
    let result = run(src, damaged_equation);
    assert_eq!(result.definition(at(x)).value, jump(damaged_equation, 4, 5));
    assert_eq!(result.definition(at(y)).value, Lookup::Unknown);
    assert!(!result.coverage().is_complete());
    for provider in ["pub use M.*\n", "pub y : (\n", "pub x :\n"] {
        let r = run(src, provider);
        assert_eq!(r.definition(at(y)).value, Lookup::Unknown);
        assert!(r.diagnostics().iter().all(|d| d.file == B));
    }
    let ambiguous = run(src, "pub x : T\npub «x» : T\ny : T\n");
    assert_eq!(ambiguous.definition(at(x)).value, Lookup::Ambiguous);
    assert_eq!(ambiguous.definition(at(y)).value, Lookup::Absent);
    assert!(suggestions(&ambiguous, x).is_empty());
    assert_eq!(
        ambiguous
            .diagnostics()
            .iter()
            .filter(|d| d.diagnostic.code == "spec.ambiguousMember")
            .count(),
        1
    );
}

#[test]
fn byte_boundaries_and_partial_names() {
    let src = "// 🦀\r\nfn f() ensures { «specs».β₁ specs.β specs.«in» } {}";
    let spec = "pub β₁ : T\npub β₂ : T\npub «in» : T\npub α : T\n";
    let r = run(src, spec);
    let start = src.find('β').unwrap() as u32;
    assert_eq!(r.definition(at(start)).value, jump(spec, 4, 9));
    assert_eq!(r.definition(at(start + 2)).value, jump(spec, 4, 9));
    for q in [
        at(start + 1),
        at(start + 3),
        at(u32::MAX),
        FilePosition {
            file: B,
            ..at(start)
        },
        FilePosition {
            target: TargetId(7),
            ..at(start)
        },
    ] {
        assert_eq!(r.definition(q).value, Lookup::NoSite);
        assert!(r.complete(q).value.is_empty());
    }
    let prefix = src.rfind('β').unwrap();
    let choices = r.complete(at(prefix as u32 + 2));
    assert_eq!(suggestions(&r, prefix as u32 + 2), ["β₁", "β₂"]);
    assert!(
        choices
            .value
            .iter()
            .all(|s| s.replacement == Span::checked(src, prefix, prefix + 2).unwrap())
    );
    let keyword = src.find("«in»").unwrap();
    let sig = spec.find("«in»").unwrap();
    assert_eq!(
        r.definition(at(keyword as u32)).value,
        jump(spec, sig, sig + "«in»".len())
    );
    assert_eq!(suggestions(&r, (keyword + "«in»".len()) as u32), ["«in»"]);
}

#[test]
fn only_the_authorized_files_participate() {
    let f = FileInput::available(A, CALLER);
    assert!(PairInput::new(TARGET, f.clone(), f).is_err());
    let missing = PairInput::new(
        TARGET,
        FileInput::unavailable(A, Unavailable::Missing),
        FileInput::available(B, "pub invalid : ("),
    )
    .unwrap();
    let result = analyze(&missing, Limits::default());
    assert_eq!(result.definition(at(740)).value, Lookup::NoSite);
    assert_eq!(result.coverage().unavailable(A), Some(Unavailable::Missing));
    assert!(
        result
            .diagnostics()
            .iter()
            .any(|d| d.file == B && d.diagnostic.code.starts_with("syntax."))
    );
    assert!(
        result
            .diagnostics()
            .iter()
            .all(|d| d.diagnostic.code != "spec.missingMember")
    );
}

#[test]
fn bounded_passes_report_their_own_input() {
    let input = input(CALLER, SPEC);
    let partial = analyze(
        &input,
        Limits {
            max_tokens: 4,
            max_nesting: 256,
        },
    );
    assert!(!partial.coverage().is_complete());
    for id in [A, B] {
        assert_eq!(
            partial
                .diagnostics()
                .iter()
                .filter(|d| d.file == id && d.diagnostic.code == "resource.limit")
                .count(),
            1
        );
    }
    assert_eq!(partial.definition(at(740)).value, Lookup::NoSite);
    assert!(
        partial
            .diagnostics()
            .iter()
            .all(|d| d.diagnostic.code != "spec.missingMember")
    );
}

#[test]
fn unknown_coverage_does_not_hide_known_targets_or_invent_others() {
    let source = "fn f() requires { specs.real specs.fake } {}";
    let x = source.find("real").unwrap() as u32;
    let y = source.find("fake").unwrap() as u32;
    let spec = "pub use Another.*\npub real : T\nreal = 1\n";
    let actual = spec.find("real").unwrap();
    let result = run(source, spec);
    assert_eq!(
        result.definition(at(x)).value,
        jump(spec, actual, actual + 4)
    );
    let unknown = result.definition(at(y));
    assert_eq!(unknown.value, Lookup::Unknown);
    assert!(!unknown.coverage.is_complete());
    assert_eq!(result.diagnostics().len(), 1);
    assert_eq!(result.diagnostics()[0].diagnostic.code, "scope.unsupported");
    assert_eq!(result.diagnostics()[0].file, B);
    let suggestions = result.complete(at(x));
    drop(result);
    assert_eq!(suggestions.value.len(), 1);
    assert_eq!(suggestions.value[0].name, "real");
    assert_eq!(suggestions.coverage, unknown.coverage);
}

#[test]
fn distinct_unavailability_reasons_survive_the_same_build() {
    let input = PairInput::new(
        TARGET,
        FileInput::unavailable(A, Unavailable::InvalidUtf8),
        FileInput::unavailable(B, Unavailable::Missing),
    )
    .unwrap();
    let a = analyze(&input, Limits::default());
    let result = a.complete(at(740));
    assert!(result.value.is_empty());
    assert_eq!(
        result.coverage.unavailable(A),
        Some(Unavailable::InvalidUtf8)
    );
    assert_eq!(result.coverage.unavailable(B), Some(Unavailable::Missing));
    assert_eq!(a.diagnostics().len(), 2);
    for failure in a.diagnostics() {
        assert_eq!(failure.origin, Pass::Input);
        assert_eq!(failure.diagnostic.code, "scope.unavailable");
        assert_eq!(
            failure.diagnostic.message,
            result.coverage.unavailable(failure.file).unwrap().message()
        );
    }
}

#[test]
fn a_truncated_provider_cannot_prove_absence() {
    let caller = "fn f() requires { specs.y } {}";
    let start = caller.find(".y").unwrap() as u32 + 1;
    let provider = "pub x : T\n".repeat(12) + "pub y : T\n";
    let pair = input(caller, &provider);
    let result = analyze(
        &pair,
        Limits {
            max_tokens: 32,
            ..Limits::default()
        },
    );
    assert!(
        result
            .diagnostics()
            .iter()
            .any(|d| d.file == B && d.diagnostic.code == "resource.limit")
    );
    assert!(result.diagnostics().iter().all(|d| d.file != A));
    assert_eq!(result.definition(at(start)).value, Lookup::Unknown);
    assert_eq!(
        analyze(&pair, Limits::default())
            .definition(at(start))
            .value,
        jump(&provider, 124, 125)
    );
}

#[test]
fn damaged_operator_does_not_prove_a_member_missing() {
    let mut dot = CALLER.to_owned();
    dot.drain(740..751);
    for name in ["larg◌◌er", "◌", "a◌◌b", "◌◌", "x◌◌", "◌«in»◌◌"] {
        let spec = SPEC.replacen("larger", name, 1);
        let invalid = run(CALLER, &spec);
        assert!(!invalid.coverage().is_complete(), "{name}");
        for pos in [376, 740] {
            assert_eq!(invalid.definition(at(pos)).value, Lookup::Unknown, "{name}");
        }
        assert!(
            !invalid
                .diagnostics()
                .iter()
                .any(|d| d.diagnostic.code == "spec.missingMember")
        );
        assert!(suggestions(&run(&dot, &spec), 740).is_empty());
    }
    let restored = run(CALLER, SPEC);
    assert_eq!(restored.definition(at(740)).value, jump(SPEC, 161, 167));
}

#[test]
fn competing_operators_do_not_choose_a_spelling() {
    for (a, b) in [
        ("a◌b", "a◌«b»"),
        ("◌in◌", "◌«in»◌"),
        ("a◌b", "«a»◌«b»"),
        ("β◌0", "«β»◌«0»"),
    ] {
        for (one, two) in [(a, b), (b, a)] {
            let spec = format!("pub {one} : T\npub {two} : U\n");
            let caller = format!("fn f() requires {{ specs.{one} specs.{two} specs. }} {{}}");
            let analysis = run(&caller, &spec);
            let mut points = caller.match_indices("specs.").map(|(i, _)| (i + 6) as u32);
            for pos in points.by_ref().take(2) {
                assert_eq!(
                    analysis.definition(at(pos)).value,
                    Lookup::Ambiguous,
                    "{spec}"
                );
            }
            assert!(suggestions(&analysis, points.next().unwrap()).is_empty());
            assert_eq!(
                analysis
                    .diagnostics()
                    .iter()
                    .filter(|d| d.diagnostic.code == "spec.ambiguousMember")
                    .count(),
                2
            );
        }
    }
}

#[test]
fn operator_suggestions_round_trip_to_the_entire_header() {
    let dot = "fn f() ensures { specs.} {}";
    let pos = dot.find('.').unwrap() + 1;
    for name in [
        "◌+◌",
        "«a»◌b",
        "◌«in»◌",
        "β◌«0»",
        "«then»◌«else»",
        "«[»◌«]»",
        "a◌«b»◌c",
    ] {
        let spec = format!("pub {name} : T\n{name} x = x\n");
        let answer = run(dot, &spec).complete(at(pos as u32));
        assert_eq!(answer.value.len(), 1, "{name}");
        let choice = &answer.value[0];
        assert_eq!(choice.replacement, Span::checked(dot, pos, pos).unwrap());
        assert_eq!(choice.name, name);
        let mut caller = dot.to_owned();
        caller.insert_str(pos, &choice.name);
        let after = run(&caller, &spec);
        assert!(after.diagnostics().is_empty(), "{name}");
        for (i, _) in name.char_indices() {
            let at_name = at((pos + i) as u32);
            assert_eq!(
                after.definition(at_name).value,
                jump(&spec, 4, 4 + name.len())
            );
            assert_eq!(
                after.complete(at_name).value[0].replacement,
                Span::checked(&caller, pos, pos + name.len()).unwrap()
            );
        }
        assert_eq!(
            after.definition(at((pos + name.len()) as u32)).value,
            Lookup::NoSite
        );
    }
}
