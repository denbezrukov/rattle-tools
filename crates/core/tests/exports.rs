use rattle_tools_core::{Limits, Span, SpecIndex, index_spec};

const SPEC: &str = include_str!("../../../fixtures/m1/a/specs/Lib.antt");

fn index(s: &str) -> SpecIndex {
    index_spec(s, Limits::default())
}

fn spelling(text: &str, span: Span) -> &str {
    &text[span.start() as usize..span.end() as usize]
}

fn names(source: &str, table: &SpecIndex) -> Vec<String> {
    table
        .exports()
        .iter()
        .map(|e| spelling(source, e.name).to_owned())
        .collect()
}

#[test]
fn one_logical_export() {
    let table = index(SPEC);
    assert!(table.is_complete());
    assert_eq!(table.diagnostics(), []);
    assert_eq!(names(SPEC, &table), ["larger"]);
    let entry = &table.exports()[0];
    assert_eq!(entry.name, Span::checked(SPEC, 161, 167).unwrap());
    assert_eq!(entry.equations, [Span::checked(SPEC, 190, 196).unwrap()]);
    let renamed = SPEC.replace("larger", "greater") + "greater _ y = y\n";
    let table = index(&renamed);
    assert_eq!(table.exports().len(), 1);
    let entry = &table.exports()[0];
    assert_eq!(entry.name, Span::checked(&renamed, 161, 168).unwrap());
    assert_eq!(entry.equations.len(), 2);
    for &head in &entry.equations {
        assert_eq!(spelling(&renamed, head), "greater");
    }
}

#[test]
fn empty_or_unknown() {
    for s in [
        &SPEC[..150],
        "",
        "-- pub a : T\n",
        "use A as B\nmod C\nfrom D use *\n",
        "hidden : T\nhidden = x\n",
    ] {
        let table = index(s);
        assert!(
            table.is_complete() && table.exports().is_empty(),
            "{s} {table:?}"
        );
        assert_eq!(table.diagnostics(), []);
    }
    for s in [
        "abbrev pub larger : ",
        "pub",
        "pub f (x : T) : T",
        "pub larger : (T",
        "pub larger : T →",
        "pub larger : T ]",
        "pub f {x : T} : T",
        "pub «unfinished",
    ] {
        let table = index(s);
        assert!(
            !table.is_complete() && table.exports().is_empty(),
            "{s} {table:?}"
        );
        assert!(
            table
                .diagnostics()
                .iter()
                .any(|d| d.code.starts_with("syntax.")),
            "{s} {table:?}"
        );
    }
    for s in [
        "pub from X use *",
        "pub from Rattle.a.specs use larger",
        "pub use Other as Lib",
        "pub data Tree : Type 0 where\n  leaf : Tree",
    ] {
        let table = index(s);
        assert!(
            !table.is_complete() && table.exports().is_empty(),
            "{s} {table:?}"
        );
        assert!(
            table
                .diagnostics()
                .iter()
                .any(|d| d.code == "scope.unsupported"),
            "{s} {table:?}"
        );
    }
}

#[test]
fn duplicate_candidate() {
    let src = "pub f : T\nf = x\npub f : U\nf = y\n";
    let table = index(src);
    assert!(table.is_complete());
    assert_eq!(table.diagnostics(), []);
    assert_eq!(names(src, &table), ["f", "f"]);
    let entries = table.exports();
    assert_ne!(entries[0].name, entries[1].name);
    assert_eq!(entries[0].equations.len(), 1);
    assert_eq!(entries[1].equations.len(), 1);
    assert!(entries[0].equations[0].start() < entries[1].name.start());
    assert!(entries[1].equations[0].start() > entries[1].name.start());
}

#[test]
fn local_damage_does_not_erase_a_signature() {
    for rhs in ["", "(x", "⦃ x )", "\"open", "{- unfinished"] {
        let src = format!("abbrev pub f : T\nf x = {rhs}");
        let table = index(&src);
        assert_eq!(names(&src, &table), ["f"]);
        assert_eq!(table.exports()[0].equations.len(), 1);
        assert!(
            table
                .diagnostics()
                .iter()
                .any(|d| d.code.starts_with("syntax.")),
            "{src} {table:?}"
        );
    }
}

#[test]
fn separate_nested_terms_from_headers() {
    // Same layout as the is_null proof in Support/Endless/Moments.antt.
    let s = "pub is_null : (x : T)
    → let p : T = record { value = x } in
      p ≡ p
is_null x = refl
pub f {ℓ (κ ≥ ℓ)} : {t : Type ℓ} → Type κ
f = {- pub fake : T -} \"pub hidden : T\"
pub g :
  (x : T
) → T
g x = outer x
  where
    outer : T → T
    outer y = y\n";
    let table = index(s);
    assert_eq!(names(s, &table), ["is_null", "f", "g"]);
    assert!(
        table.is_complete() && table.diagnostics().is_empty(),
        "{table:?}"
    );
    assert!(table.exports().iter().all(|e| e.equations.len() == 1));
}

#[test]
fn mark_order_and_name_syntax() {
    for s in [
        "pub abbrev f : T",
        "pub pub f : T",
        "unfoldable axiom pub f : T",
        "pub let : T",
        "pub 1 : T",
        "pub «_» : T",
        "pub «two words» : T",
        "pub ?bad : T",
        "pub f {} : T",
        "pub f {x} {y} : T",
        "pub f {x, y} : T",
        "pub f {a ≥} : T",
        "pub f : T = x",
        "pub f : λ",
        "pub f : T ; pub g : U",
        "pub f : T → → X",
        "pub f : T : U",
        "pub a.x : T",
        "pub f : {! x }",
        "pub f : {t : T} → x ]",
    ] {
        let table = index(s);
        assert!(
            table.exports().is_empty() && !table.is_complete() && !table.diagnostics().is_empty(),
            "{s} {table:?}"
        );
    }
    for prefix in [
        "axiom pub",
        "unfoldable abbrev pub",
        "instance pub",
        "pattern abbrev pub",
        "pub",
    ] {
        let s = format!("{prefix} «if» : T\n");
        let table = index(&s);
        assert!(
            table.is_complete() && table.diagnostics().is_empty(),
            "{s} {table:?}"
        );
        assert_eq!(names(&s, &table), ["«if»"]);
    }
}

#[test]
fn contextual_names_and_duplicate_spelling() {
    let source = "pub from : T\nfrom x = x\npub «let» : T\n«let» = ok\npub bar : T\n«bar» = a\nbar : V\nbar = b";
    let table = index(source);
    assert_eq!(names(source, &table), ["from", "«let»", "bar"]);
    assert!(
        table.is_complete() && table.diagnostics().is_empty(),
        "{table:?}"
    );
    for e in table.exports() {
        assert_eq!(e.equations.len(), 1, "{e:?}");
    }
}

#[test]
fn layout_controls_visibility() {
    let s = "  -- 🦀\r\n  pub f : T\r\n  f = record { x = \"}\" }\r\n  pub g : U\r\n  g = a";
    let table = index(s);
    assert!(
        table.is_complete() && table.diagnostics().is_empty(),
        "{table:?}"
    );
    assert_eq!(names(s, &table), ["f", "g"]);
    for s in [
        "pub f : T\nf = (\npub trapped : T\n)",
        "mutual\n  pub trapped : T\n  trapped = x",
        "  pub f : T\npub trapped : T",
        "pub f : T\nf = x\n  pub trapped : T",
        "pub f : T\nf = [\npub trapped : T\n]",
    ] {
        let table = index(s);
        assert!(!table.is_complete(), "{s} {table:?}");
        assert!(
            !names(s, &table).iter().any(|n| n == "trapped"),
            "{s} {table:?}"
        );
    }
}

#[test]
fn resource_refusal_never_proves_absence() {
    let s = "pub ready : T\nready = x\npub next : (((T)))";
    for max_tokens in 0..=10 {
        let table = index_spec(
            s,
            Limits {
                max_tokens,
                max_nesting: 100,
            },
        );
        assert!(!table.is_complete());
        assert!(
            table
                .diagnostics()
                .iter()
                .any(|d| d.code == "resource.limit")
        );
    }
    let table = index_spec(
        s,
        Limits {
            max_tokens: 100,
            max_nesting: 2,
        },
    );
    assert_eq!(names(s, &table), ["ready"]);
    assert!(!table.is_complete());
    assert!(
        table
            .diagnostics()
            .iter()
            .any(|d| d.code == "resource.limit")
    );
}

#[test]
fn budget_exhaustion_is_not_a_syntax_diagnostic() {
    let source = "pub f : (((T)))\nf = y\n";
    for max_tokens in 0..=23 {
        let limits = Limits {
            max_tokens,
            max_nesting: 2,
        };
        let table = index_spec(source, limits);
        assert!(table.exports().is_empty());
        assert_eq!(table.diagnostics().len(), 1, "{max_tokens} {table:?}");
        assert_eq!(table.diagnostics()[0].code, "resource.limit");
    }
}

#[test]
fn declaration_heads_have_context() {
    let source = "instance Frac-coded : Coded Frac
instance abbrev pub word_kind : Kind
pub instance : Bool
instance = true
pub pattern : T
pattern = a
(x ∷ xs) ++ ys = x ∷ (xs ++ ys)";
    let table = index(source);
    assert_eq!(names(source, &table), ["word_kind", "instance", "pattern"]);
    assert!(
        table.is_complete() && table.diagnostics().is_empty(),
        "{table:?}"
    );
    assert_eq!(table.exports()[1].equations.len(), 1);
    assert_eq!(table.exports()[2].equations.len(), 1);
    for s in [
        "pattern pub x : T",
        "pattern unfoldable pub x : T",
        "instance pattern abbrev pub f : T",
        "pub f : {!}",
        "pub f : {! x !} →",
    ] {
        let table = index(s);
        assert!(
            table.exports().is_empty() && !table.is_complete(),
            "{s} {table:?}"
        );
    }
    for s in ["pub f : {! x !}", "pub f : {!!}", "pub f : {! (x) !} → T"] {
        let table = index(s);
        assert_eq!(names(s, &table), ["f"], "{s} {table:?}");
        assert!(table.is_complete() && table.diagnostics().is_empty());
    }
}

#[test]
fn a_qualified_equation_is_not_a_local_definition() {
    let source = "pub Mod : T\nMod.name x = x\n";
    let table = index(source);
    assert_eq!(names(source, &table), ["Mod"]);
    assert!(table.exports()[0].equations.is_empty());
    assert!(!table.diagnostics().is_empty());
}

#[test]
fn escaped_names_retain_the_lexers_unicode_rules() {
    for ch in [
        '\u{ad}',
        '\u{378}',
        '\u{5d0}',
        '\u{200b}',
        '\u{202e}',
        '\u{e000}',
        '\u{2060}',
        '\u{10fffd}',
    ] {
        for name in [format!("lar{ch}ger"), format!("«lar{ch}ger»")] {
            let table = index(&format!("pub {name} : T"));
            assert!(
                table.exports().is_empty()
                    && !table.is_complete()
                    && !table.diagnostics().is_empty(),
                "{name:?} {table:?}"
            );
        }
    }
    for source in [
        "pub «let» : T",
        "pub «0» : T",
        "pub «αβ» : T",
        "pub «--literal» : T",
    ] {
        let table = index(source);
        assert!(
            table.is_complete() && table.exports().len() == 1,
            "{source} {table:?}"
        );
    }
}

#[test]
fn a_new_declaration_ends_the_equation_group() {
    for middle in [
        "pub pub larger : U",
        "pub abbrev larger : U",
        "abbrev axiom pub larger : U",
        "private : T",
        "pub other : V",
        "pub larger :",
        "pub from X use larger",
    ] {
        let s = format!("pub larger : T\n{middle}\nlarger x = x");
        let table = index(&s);
        assert_eq!(spelling(&s, table.exports()[0].name), "larger");
        assert!(table.exports()[0].equations.is_empty(), "{s} {table:?}");
    }
    let table = index("pub larger : T\nunfolding g\nlarger x = g x\n-- comment\nlarger y = y");
    assert_eq!(table.exports()[0].equations.len(), 2);
    let axiom = index("axiom pub f : T\nf = y");
    assert!(axiom.exports()[0].equations.is_empty());
}

#[test]
fn damaged_header_tokens_never_define_a_member() {
    for s in [
        "pub f : @",
        "pub f : T @",
        "pub f : »",
        "pub f : X → (A @ T)",
        "pub f : «\u{200b}X»",
        "pub f : «_»",
        "pub f : T@1",
    ] {
        let table = index(s);
        assert!(
            table.exports().is_empty() && !table.is_complete() && !table.diagnostics().is_empty(),
            "{s:?} {table:?}"
        );
    }
    let table = index("pub f : {- @ » -} T\nf = \"@ »\"");
    assert!(table.is_complete() && table.exports().len() == 1);
    assert_eq!(table.diagnostics(), []);
}

#[test]
fn fixity_lines_do_not_end_a_definition() {
    for assoc in ["infix", "infixl", "infixr"] {
        let s = format!(
            "pub f : T → T\nunfolding g\n{assoc} 6 ◌+◌ ◌*◌\nf zero = g zero\n{assoc} 4 ◌-◌\nf x = x\n"
        );
        let table = index(&s);
        assert!(
            table.is_complete() && table.diagnostics().is_empty(),
            "{s} {table:?}"
        );
        assert_eq!(names(&s, &table), ["f"]);
        assert_eq!(table.exports()[0].equations.len(), 2, "{s} {table:?}");
    }
    for line in [
        "infix 6",
        "infixl foo",
        "infixr 6 pub another : T",
        "unfolding g = h",
    ] {
        let s = format!("pub f : T\n{line}\nf = x");
        let table = index(&s);
        assert!(table.exports()[0].equations.is_empty(), "{s} {table:?}");
    }
}

#[test]
fn qualified_unfolding_names_can_end_in_contextual_words() {
    let source = "pub f : T\nunfolding Complex.mul DFunLike.coe\nf x = x";
    let table = index(source);
    assert!(
        table.is_complete() && table.diagnostics().is_empty(),
        "{table:?}"
    );
    assert_eq!(table.exports()[0].equations.len(), 1);
}

#[test]
fn public_instance_sets_are_not_signatures() {
    for set in [
        "pub instances s = (a, b)",
        "pub instances choices = named",
        "pub instances projections = recordName.0.1",
        "pub instances high = Fields.4_294_967_295",
        "pub instances words = 3.name",
        "pub instances one = (x)",
        "pub instances «in» = M.coe",
        "pub {- set -} instances all =\n  (other, A.x, «in»,)",
        "pub instances ring =\n  (one,\n  two)",
    ] {
        let src = format!("pub f : T\n{set}\nf = x\npub g : T\ng = x\n");
        let table = index(&src);
        assert!(!table.is_complete(), "{set}");
        assert_eq!(names(&src, &table), ["f", "g"]);
        assert!(table.exports()[0].equations.is_empty());
        assert_eq!(table.exports()[1].equations.len(), 1);
        let [diagnostic] = table.diagnostics() else {
            panic!("{set} {table:?}")
        };
        assert_eq!(diagnostic.code, "scope.unsupported", "{set}");
        assert_eq!(spelling(&src, diagnostic.span), "instances");
    }
}

#[test]
fn instances_can_still_name_a_function() {
    let src = "pub instances : T → T\ninstances x = x\ninstances y = M.coe\n";
    let table = index(src);
    assert!(table.is_complete() && table.diagnostics().is_empty());
    assert_eq!(names(src, &table), ["instances"]);
    assert_eq!(table.exports()[0].equations.len(), 2);

    let private = index("instances tools = (a, b)\n");
    assert!(private.is_complete() && private.diagnostics().is_empty());
    assert!(private.exports().is_empty());
}

#[test]
fn malformed_instance_sets_stay_damaged() {
    for src in [
        "pub instances",
        "pub instances s",
        "pub instances = a",
        "pub instances s =",
        "pub instances s = (a, b",
        "pub instances s = X.",
        "pub instances s = 2.3",
        "pub instances s = A.0x100000000",
        "pub instances s = A.4_294_967_296",
        "pub instances s = ()",
        "pub instances s = (,)",
        "pub instances s = (x,)",
        "pub instances s = (x,,y)",
        "pub instances s = (x, pub y)",
        "pub instances s = a b",
        "pub instances s = (a) b",
        "pub instances 1 = a",
        "pub instances s = @",
        "pub «instances» s = x",
        "abbrev pub instances s = x",
    ] {
        let table = index(src);
        assert!(table.exports().is_empty() && !table.is_complete(), "{src}");
        assert!(
            table
                .diagnostics()
                .iter()
                .any(|d| d.code == "syntax.declaration"),
            "{src} {table:?}"
        );
    }
}

#[test]
fn dotted_reference_segments_can_be_numeric() {
    for name in [
        "pkg.1",
        "3.a",
        "A.0.f",
        "A.12.B",
        "pkg.0xff",
        "A.0xffff_ffff",
        "A.0b1",
        "A.0o7",
    ] {
        let src = format!("pub f : T\nunfolding {name} g\nf = a");
        let table = index(&src);
        assert!(
            table.is_complete() && table.diagnostics().is_empty(),
            "{src} {table:?}"
        );
        assert_eq!(table.exports()[0].equations.len(), 1);
    }
    for bad in [
        "2.3",
        "0",
        "A.",
        "a..b",
        "A .1",
        "A. 1",
        "A.4294967296",
        "B.0x100000000",
        "B.--word",
    ] {
        let src = format!("pub f : T\nunfolding {bad}\nf = a");
        let table = index(&src);
        assert!(!table.is_complete(), "{src} {table:?}");
        assert!(table.exports()[0].equations.is_empty());
    }
}

#[test]
fn operator_holes_alternate_with_atoms() {
    for name in [
        "◌",
        "◌◌",
        "larg◌◌er",
        "x◌◌",
        "◌◌«in»",
        "«a»◌◌«b»",
        "a«b»",
        "«a»b",
        "«a»«b»",
        "◌«»",
        "«_»◌x",
        "◌«?x»",
        "◌«deriving»◌",
        "◌«a◌b»",
        "«a»◌«b c»",
    ] {
        for line in [format!("pub {name} : T"), format!("pub f : {name}")] {
            let text = format!("pub before : T\n{line}\npub after : T\n");
            let table = index(&text);
            assert!(!table.is_complete(), "{text} {table:?}");
            assert_eq!(names(&text, &table), ["before", "after"], "{line}");
            assert_eq!(table.diagnostics()[0].code, "syntax.declaration", "{line}");
        }
    }
}

#[test]
fn operator_spellings_keep_their_full_spans() {
    for (plain, escaped) in [
        ("a◌b", "a◌«b»"),
        ("◌in◌", "◌«in»◌"),
        ("a◌b", "«a»◌b"),
        ("β◌0◌λ", "«β»◌«0»◌«λ»"),
        ("◌+◌", "◌«+»◌"),
        ("in◌then", "«in»◌«then»"),
    ] {
        let text = format!("pub {plain} : T\n{escaped} x = x\npub {escaped} : U\n{plain} y = y\n");
        let table = index(&text);
        assert!(
            table.is_complete() && table.diagnostics().is_empty(),
            "{text} {table:?}"
        );
        assert_eq!(names(&text, &table), [plain, escaped]);
        for (export, head) in table.exports().iter().zip([escaped, plain]) {
            assert_eq!(export.equations.len(), 1);
            let start = text.find(&format!("\n{head} ")).unwrap() + 1;
            assert_eq!(
                export.equations[0],
                Span::checked(&text, start, start + head.len()).unwrap()
            );
        }
    }
}

#[test]
fn escaped_atoms_do_not_join_across_gaps_or_delimiters() {
    for line in [
        "pub«f» : T",
        "pub «f»: T",
        "pub «f» :«T»",
        "pub «f»◌ «g» : T",
        "pub «f»{- -}◌g : T",
    ] {
        let table = index(line);
        assert!(
            table.exports().is_empty() && !table.is_complete(),
            "{line} {table:?}"
        );
    }
    let text = "pub «f»◌«g»{l} : T\ninfixl 6 «f»◌g\nunfolding M.f◌«g»\nf◌g(x) = x\nf◌«g» =\n";
    let table = index(text);
    assert_eq!(names(text, &table), ["«f»◌«g»"]);
    assert!(table.is_complete(), "{table:?}");
    let heads = table.exports()[0]
        .equations
        .iter()
        .map(|&s| spelling(text, s))
        .collect::<Vec<_>>();
    assert_eq!(heads, ["f◌g", "f◌«g»"]);
    assert_eq!(table.diagnostics()[0].code, "syntax.equation");
}

#[test]
fn spelling_alone_does_not_make_a_name() {
    // Removing the escapes can turn a name into a numeral or a named hole.
    // Neither pattern can supply a simple equation head.
    for (name, pattern) in [("«0»", "0"), ("?q◌«a»", "?q◌a")] {
        let text = format!("pub {name} : T\n{pattern} x = x\n");
        let table = index(&text);
        assert_eq!(names(&text, &table), [name]);
        assert!(table.exports()[0].equations.is_empty());
    }
    let text = "pub α◌«in»◌β : T\n";
    for max_tokens in 1..=12 {
        let table = index_spec(
            text,
            Limits {
                max_tokens,
                ..Limits::default()
            },
        );
        if table.is_complete() {
            assert_eq!(names(text, &table), ["α◌«in»◌β"]);
        } else {
            assert!(table.exports().is_empty(), "{max_tokens} {table:?}");
        }
    }
}

#[test]
fn an_escape_cannot_end_just_before_a_byte_literal() {
    for byte in ["b'x'", "b' '", "b'}'", "b'\\x61'", "b'\\n'"] {
        let term = format!("a◌«b»{byte}");
        let text = format!("pub before : T\npub f : {term}\npub after : T\n");
        let table = index(&text);
        assert_eq!(names(&text, &table), ["before", "after"]);
        assert!(!table.is_complete() && !table.diagnostics().is_empty());
        let text = format!("pub f : T\nf x = {term}\n");
        let table = index(&text);
        assert_eq!(names(&text, &table), ["f"]);
        assert_eq!(table.exports()[0].equations.len(), 1);
        assert_eq!(table.diagnostics()[0].code, "syntax.equation");
    }
    for term in [
        "a◌«b» b'x'",
        "b'x'«b»",
        "a◌«b»{- gap -}b'x'",
        "{!a◌«b»!}",
        "a◌«b»--end",
    ] {
        let text = format!("pub f : {term}\n");
        let table = index(&text);
        assert!(
            table.is_complete() && table.diagnostics().is_empty(),
            "{text} {table:?}"
        );
        assert_eq!(names(&text, &table), ["f"]);
    }
}

#[test]
fn a_damaged_suffix_cannot_attach_a_shorter_equation() {
    for name in ["f", "a◌«b»", "◌«in»", "«a»◌x"] {
        for suffix in [
            "@", "@1", "»", "\u{200b}", "\u{5d0}", "b'x'", "0x", "0X11", "1_",
        ] {
            if !name.ends_with('»') && suffix.starts_with(['b', '0', '1']) {
                // In a plain name this can be part of a longer legal word.
                continue;
            }
            let text = format!("pub {name} : T\n{name}{suffix} x = x\n");
            let table = index(&text);
            assert_eq!(names(&text, &table), [name]);
            assert!(table.exports()[0].equations.is_empty(), "{text} {table:?}");
            assert!(!table.diagnostics().is_empty(), "{text}");
        }
        for arg in [" b'x'", "{- gap -}b'\\n'", "(x)"] {
            let text = format!("pub {name} : T\n{name}{arg} = x\n");
            let table = index(&text);
            assert!(
                table.is_complete() && table.diagnostics().is_empty(),
                "{text} {table:?}"
            );
            assert_eq!(table.exports()[0].equations.len(), 1);
        }
    }
}
