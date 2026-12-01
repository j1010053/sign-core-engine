//! A Sign's own `phon:` rules are cyclic: they run on that Sign's product at
//! every layer where it is realized, before its realization branch rules and
//! before the grammar-wide (global trait) rules that run once on the phrase.
//! All derivations use the complete `derive` entry.

use conlang_language::construction::{SlotFiller, SlotMap};
use conlang_language::{compile_system, Language};

const SOURCE: &str = r#"Symbol a
Symbol b
Symbol e
Symbol i
Symbol p
Symbol x

Class vowel {a, e, i}

global trait Raising:
    phon:
        e => i / _ x

sign pa:
    phon:
        /pa/
        a => e

trait Fronting:
    phon:
        a => e

sign pt:
    belongs Fronting
    phon:
        /pa/

sign pai:
    syn:
        feature:
            number = enum(one, two)
            number = two
    phon:
        /pa/
        a => e
        realization:
            case [syn.number]:
                [two]:
                    e => i
                base:

sign Wrap:
    syn:
        slots:
            inner [*]
    phon:
        /{$slot.inner}x/

sign Inner:
    syn:
        slots:
            stem [*]
    phon:
        /{$slot.stem}a/
        a => e / _ #

sign Outer:
    syn:
        slots:
            clause [*]
    phon:
        /{$slot.clause}ab/
        e => i
"#;

fn system() -> conlang_language::system::CompiledSystem {
    compile_system(Language::parse(SOURCE).unwrap()).unwrap()
}

#[test]
fn local_rules_apply_alike_at_root_and_in_filler_position() {
    let system = system();
    let direct = system.derive("pa", &[], &SlotMap::identity()).unwrap();
    assert_eq!(direct.realization.input.as_str(), "pe");

    let stored = system
        .derive(
            "Wrap",
            &[SlotFiller::sign("inner", "pa")],
            &SlotMap::identity(),
        )
        .unwrap();
    let derived = system
        .derive(
            "Wrap",
            &[SlotFiller::token("inner", &direct.token)],
            &SlotMap::identity(),
        )
        .unwrap();
    // The filler keeps its own `a => e`; the global rule then sees `ex`.
    for derivation in [&stored, &derived] {
        assert_eq!(derivation.realization.input.as_str(), "pex");
        assert_eq!(derivation.surface, "pix");
    }
}

#[test]
fn trait_template_rules_match_direct_sign_rules_in_both_positions() {
    let system = system();
    for name in ["pa", "pt"] {
        let direct = system.derive(name, &[], &SlotMap::identity()).unwrap();
        assert_eq!(direct.realization.input.as_str(), "pe", "{name}");
        let wrapped = system
            .derive(
                "Wrap",
                &[SlotFiller::sign("inner", name)],
                &SlotMap::identity(),
            )
            .unwrap();
        assert_eq!(wrapped.realization.input.as_str(), "pex", "{name}");
    }
}

#[test]
fn local_rules_run_before_global_rules_on_the_sign_product_only() {
    let system = system();
    let derivation = system.derive("pa", &[], &SlotMap::identity()).unwrap();
    // `e => i / _ x` cannot fire on `pe`: global rules see the local output
    // but local rules never see material outside their own Sign.
    assert_eq!(derivation.surface, "pe");

    let wrapped = system
        .derive(
            "Wrap",
            &[SlotFiller::sign("inner", "pa")],
            &SlotMap::identity(),
        )
        .unwrap();
    // Global-before-local would leave `pax` → local `a => e` → `pex`.
    assert_eq!(wrapped.surface, "pix");
}

#[test]
fn nested_layers_realize_inner_first() {
    let system = system();
    let inner = system
        .derive(
            "Inner",
            &[SlotFiller::sign("stem", "pa")],
            &SlotMap::identity(),
        )
        .unwrap();
    // pa → pe (pa's rule); Inner: pe+a → pea → pee (`a => e / _ #`).
    assert_eq!(inner.realization.input.as_str(), "pee");

    let outer = system
        .derive(
            "Outer",
            &[SlotFiller::token("clause", &inner.token)],
            &SlotMap::identity(),
        )
        .unwrap();
    // Outer reads Inner's realized `pee`: pee+ab → peeab → piiab. A root-only
    // pass would have dropped both filler rules (`paaab`).
    assert_eq!(outer.realization.input.as_str(), "piiab");
}

#[test]
fn local_rules_run_between_template_and_branch_rules() {
    let system = system();
    // /pa/ → local `a => e` → pe → branch `e => i` → pi, at root and as filler.
    let direct = system.derive("pai", &[], &SlotMap::identity()).unwrap();
    assert_eq!(direct.realization.input.as_str(), "pi");
    let wrapped = system
        .derive(
            "Wrap",
            &[SlotFiller::sign("inner", "pai")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(wrapped.realization.input.as_str(), "pix");
}
