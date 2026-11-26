//! The tutorial's object-placement grammar through complete public derivation.
//! Orthographic fixture forms are not an analysis of English phonology.

use conlang_language::construction::{CxgError, SlotFiller, SlotMap};
use conlang_language::{
    check_language, compile_system, CaseBranchStatus, CompiledSystem, DerivationContext, Dim,
    Language, SystemDerivation, SystemError,
};

const SOURCE: &str = include_str!("../../../tutorials/english-phrasal-verbs/phrases.lang");

fn compile(source: &str) -> CompiledSystem {
    let language = Language::parse(source).expect("phrasal-verb tutorial parses");
    let report = check_language(&language);
    assert!(!report.has_errors(), "{:?}", report.diagnostics());
    compile_system(language).expect("phrasal-verb tutorial compiles")
}

fn context(order: &str) -> DerivationContext {
    DerivationContext::new().feature(Dim::Syn, "order", order)
}

fn derive(
    system: &CompiledSystem,
    verb: &str,
    object: &str,
    order: &str,
) -> Result<SystemDerivation, SystemError> {
    system.derive_with_context(
        verb,
        &[SlotFiller::sign("object", object)],
        &SlotMap::identity(),
        context(order),
    )
}

fn assert_clean(result: &SystemDerivation, expected: &str) {
    assert!(!result.has_errors(), "{:?}", result.diagnostics);
    assert_eq!(result.surface, expected);
    assert!(result.token.is_saturated());
}

fn assert_order_trace(result: &SystemDerivation, order: &str) {
    let selected = if order == "joined" { 0 } else { 1 };
    let matched: Vec<_> = result
        .cases
        .iter()
        .filter(|record| record.status == CaseBranchStatus::Matched)
        .collect();
    assert_eq!(matched.len(), 1, "{:?}", result.cases);
    assert_eq!(matched[0].branch, selected);
    assert!(matched[0].source.line > 0);
    assert!(result
        .cases
        .iter()
        .all(|record| record.status != CaseBranchStatus::MoreSpecificBlocked));
    assert!(result.realization.branch.is_none(), "order is a Sign case");
}

fn positive_matrix(system: &CompiledSystem) {
    for (verb, object, order, expected) in [
        ("GiveUp", "plan", "joined", "give up the plan"),
        ("GiveUp", "plan", "split", "give the plan up"),
        ("GiveUp", "it", "split", "give it up"),
        ("PutOff", "meeting", "joined", "put off the meeting"),
        ("PutOff", "meeting", "split", "put the meeting off"),
        ("PutOff", "it", "split", "put it off"),
        ("LookAfter", "child", "joined", "look after the child"),
        ("LookAfter", "her", "joined", "look after her"),
        ("PutUpWith", "noise", "joined", "put up with the noise"),
        ("PutUpWith", "it", "joined", "put up with it"),
    ] {
        let result = derive(system, verb, object, order)
            .unwrap_or_else(|error| panic!("{verb}({object}), {order}: {error}"));
        assert_clean(&result, expected);
        assert_eq!(result.token.sem.role("theme").unwrap().source.sign, object);
        if matches!(verb, "GiveUp" | "PutOff") {
            assert_order_trace(&result, order);
        } else {
            assert!(result.cases.is_empty());
        }
    }
}

#[test]
fn tutorial_round_trip_preserves_the_full_positive_derivation_matrix() {
    positive_matrix(&compile(SOURCE));
    let canonical = Language::parse(SOURCE).unwrap().dump();
    assert_eq!(Language::parse(&canonical).unwrap().dump(), canonical);
    positive_matrix(&compile(&canonical));
}

#[test]
fn joined_weak_pronouns_fail_the_selected_branch_instead_of_falling_back() {
    let system = compile(SOURCE);
    for verb in ["GiveUp", "PutOff"] {
        for object in ["it", "her"] {
            let error = derive(&system, verb, object, "joined").unwrap_err();
            assert!(
                matches!(
                    &error,
                    SystemError::Construction(CxgError::SlotFeatureConflict {
                        slot, feature, expected, actual
                    }) if slot == "object" && feature == "form"
                        && expected == "full" && actual == "weak_pronoun"
                ),
                "{verb}({object}): {error}"
            );
            // The same input really can take the base branch when requested.
            let split = derive(&system, verb, object, "split").unwrap();
            assert!(!split.has_errors());
            assert_order_trace(&split, "split");
        }
    }
}

#[test]
fn fixed_order_predicates_reject_split_outside_the_declared_domain() {
    let system = compile(SOURCE);
    for (verb, object) in [("LookAfter", "her"), ("PutUpWith", "it")] {
        let error = derive(&system, verb, object, "split").unwrap_err();
        assert!(
            matches!(
                &error,
                SystemError::DerivationFeatureOutOfDomain {
                    dim: Dim::Syn, name, value, domain
                } if name == "order" && value == "split" && domain == "joined"
            ),
            "{verb}: {error}"
        );
    }
}

#[test]
fn alternating_order_preserves_lexical_identity_and_the_complete_meaning() {
    let system = compile(SOURCE);
    for (verb, object, sense) in [
        ("GiveUp", "plan", "ABANDON"),
        ("PutOff", "meeting", "POSTPONE"),
    ] {
        let joined = derive(&system, verb, object, "joined").unwrap();
        let split = derive(&system, verb, object, "split").unwrap();
        let stored = system.effective_language().sign_named(verb).unwrap();
        assert_eq!(joined.token.construction_id, stored.id);
        assert_eq!(split.token.construction_id, stored.id);
        assert_eq!(joined.token.sem, split.token.sem);
        assert_eq!(joined.token.sem.primary_sense().unwrap().gloss, sense);
        let theme = joined.token.sem.role("theme").unwrap();
        assert_eq!(theme.source.sign, object);
        assert_eq!(
            theme.construction_id.as_ref(),
            Some(&system.effective_language().sign_named(object).unwrap().id)
        );
        assert_ne!(joined.surface, split.surface);
        assert_order_trace(&joined, "joined");
        assert_order_trace(&split, "split");
        assert!(joined.occurrences.iter().any(|occurrence| {
            occurrence.slot_path == "object"
                && occurrence.constraints.contains(&(
                    Dim::Syn,
                    "form".to_owned(),
                    "full".to_owned(),
                ))
        }));
    }
}

#[test]
fn occurrence_restrictions_do_not_mutate_the_stored_language() {
    let system = compile(SOURCE);
    let before = system.effective_language().dump();
    for verb in ["GiveUp", "PutOff"] {
        assert!(derive(&system, verb, "it", "joined").is_err());
        assert!(!derive(&system, verb, "it", "split").unwrap().has_errors());
        assert!(!derive(&system, verb, "plan", "joined")
            .unwrap()
            .has_errors());
        assert!(!derive(&system, verb, "plan", "split").unwrap().has_errors());
    }
    assert_eq!(system.effective_language().dump(), before);
    let pronoun = system.evaluate_sign("it").unwrap();
    assert_eq!(
        pronoun
            .sign
            .project(Dim::Syn, &system.ontology)
            .get("syn.form"),
        Some("weak_pronoun")
    );
    let noun = system.evaluate_sign("plan").unwrap();
    assert_eq!(
        noun.sign
            .project(Dim::Syn, &system.ontology)
            .get("syn.form"),
        Some("full")
    );
}

#[test]
fn missing_required_order_or_object_cannot_produce_a_surface() {
    let system = compile(SOURCE);
    for verb in ["GiveUp", "PutOff"] {
        let missing_order = system
            .derive(
                verb,
                &[SlotFiller::sign("object", "plan")],
                &SlotMap::identity(),
            )
            .unwrap_err();
        assert!(
            missing_order.to_string().contains("(P75)"),
            "{missing_order}"
        );
        assert!(missing_order.to_string().contains("syn.order"));
        for order in ["joined", "split"] {
            let missing_object = system
                .derive_with_context(verb, &[], &SlotMap::identity(), context(order))
                .unwrap_err();
            assert!(
                matches!(
                    &missing_object,
                    SystemError::Construction(CxgError::Unsaturated(slots))
                        if slots == &["object".to_owned()]
                ),
                "{verb}, {order}: {missing_object}"
            );
        }
    }
}

#[test]
fn the_intransitive_sense_has_its_own_meaning_and_zero_object_valency() {
    let system = compile(SOURCE);
    let result = system
        .derive("GiveUpIntransitive", &[], &SlotMap::identity())
        .unwrap();
    assert_clean(&result, "give up");
    assert_eq!(
        result.token.sem.primary_sense().unwrap().gloss,
        "STOP_TRYING"
    );
    assert!(result.token.sem.role("theme").is_none());
    assert_ne!(
        result.token.construction_id,
        system.effective_language().sign_named("GiveUp").unwrap().id
    );
    let error = system
        .derive(
            "GiveUpIntransitive",
            &[SlotFiller::sign("object", "plan")],
            &SlotMap::identity(),
        )
        .unwrap_err();
    assert!(
        matches!(
            &error,
            SystemError::Construction(CxgError::UnknownSlot { slot, .. }) if slot == "object"
        ),
        "{error}"
    );
}

#[test]
fn a_prederived_object_phrase_keeps_its_internal_structure_in_both_orders() {
    let system = compile(SOURCE);
    for adjective in [false, true] {
        let mut fillers = vec![SlotFiller::sign("noun", "meeting_noun")];
        if adjective {
            fillers.push(SlotFiller::sign("adjective", "important"));
        }
        // Evaluate the NP in its own context before filling the predicate.
        // Source-level nested autofill currently forwards the parent's order
        // context to FullNP, which does not declare syn.order.
        let np = system
            .derive("FullNP", &fillers, &SlotMap::identity())
            .unwrap();
        let phrase = if adjective {
            "the important meeting"
        } else {
            "the meeting"
        };
        assert_clean(&np, phrase);
        for (order, expected) in [
            ("joined", format!("put off {phrase}")),
            ("split", format!("put {phrase} off")),
        ] {
            let result = system
                .derive_with_context(
                    "PutOff",
                    &[SlotFiller::token("object", &np.token)],
                    &SlotMap::identity(),
                    context(order),
                )
                .unwrap();
            assert_clean(&result, &expected);
            assert_order_trace(&result, order);
            let theme = result.token.sem.role("theme").unwrap();
            assert_eq!(theme, &np.token.sem);
            assert_eq!(theme.role("head").unwrap().source.sign, "meeting_noun");
            assert_eq!(theme.role("modifier").is_some(), adjective);
            assert!(result
                .occurrences
                .iter()
                .any(|item| item.slot_path == "object"));
        }
    }
}
