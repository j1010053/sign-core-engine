//! Complete production derivation of lexical occurrences; no synthetic wrapper.
use conlang_language::construction::{self, CxgError, SlotFiller, SlotMap};
use conlang_language::{compile_system, DerivationContext, Dim, Language};

const SOURCE: &str = r#"Symbol a
Symbol e
Class vowel {a, e}

sign word:
    syn:
        feature:
            number = enum(singular, plural)
    sem:
        feature:
            count = enum(singular, plural)
            count => $self.syn.number
    phon:
        /a/
        realization:
            case [syn.number]:
                [plural]:
                    a => e
                base:
"#;

#[test]
fn lexical_occurrence_runs_features_and_realization_without_mutating_source() {
    let language = Language::parse(SOURCE).unwrap();
    let system = compile_system(language.clone()).unwrap();
    for (number, surface) in [("plural", "e"), ("singular", "a"), ("plural", "e")] {
        let result = system
            .derive_with_context(
                "word",
                &[],
                &SlotMap::identity(),
                DerivationContext::new().feature(Dim::Syn, "number", number),
            )
            .unwrap();
        assert_eq!(result.surface, surface);
        assert_eq!(result.token.sem.field("count"), Some(number));
        assert_eq!(
            result.token.construction_id,
            language.sign_named("word").unwrap().id
        );
        assert!(!result.cases.is_empty());
        assert_eq!(system.language(), &language);
    }
    assert!(system
        .derive(
            "word",
            &[SlotFiller::sign("nonexistent", "word")],
            &SlotMap::identity()
        )
        .is_err());
    assert!(
        system.derive("word", &[], &SlotMap::identity()).is_err(),
        "required context may not silently fall back"
    );
    // The legacy construction-only API keeps its narrower contract.
    assert!(matches!(
        construction::apply_with(
            &language,
            &system.ontology,
            "word",
            &[],
            &SlotMap::identity()
        ),
        Err(CxgError::NotAConstruction(_))
    ));
}
