//! Executable German and Mandarin authoring examples; no new engine primitives.
use conlang_language::construction::{CxgError, SlotFiller, SlotMap};
use conlang_language::{
    check_language, compile_system, CaseBranchStatus, CompiledSystem, DerivationContext, Dim,
    Language, SystemDerivation, SystemError,
};

const DE: &str = include_str!("../../../tutorials/german-separable-verbs/phrases.lang");
const ZH: &str = include_str!("../../../tutorials/mandarin-separable-verbs/phrases.lang");

fn compile(source: &str) -> CompiledSystem {
    let language = Language::parse(source).unwrap();
    let validation = check_language(&language);
    assert!(!validation.has_errors(), "{:?}", validation.diagnostics());
    compile_system(language).unwrap()
}

fn derive(
    system: &CompiledSystem,
    sign: &str,
    arguments: &[(&str, &str)],
    feature: Option<(&str, &str)>,
) -> Result<SystemDerivation, SystemError> {
    let fillers: Vec<_> = arguments
        .iter()
        .map(|(slot, value)| SlotFiller::sign(slot, value))
        .collect();
    let context = feature.map_or_else(DerivationContext::new, |(name, value)| {
        DerivationContext::new().feature(Dim::Syn, name, value)
    });
    system.derive_with_context(sign, &fillers, &SlotMap::identity(), context)
}

fn clean(result: &SystemDerivation, surface: &str) {
    assert!(!result.has_errors(), "{:?}", result.diagnostics);
    assert_eq!(result.surface, surface);
    assert!(result.token.is_saturated());
}

fn prag<'a>(result: &'a SystemDerivation, key: &str) -> Option<&'a str> {
    result
        .token
        .prag
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

#[test]
fn german_clause_position_controls_separation_and_preserves_the_proposition() {
    let system = compile(DE);
    let before = system.effective_language().dump();
    let mut meanings = Vec::new();
    for (clause, surface, force) in [
        ("v2", "er steht heute früh auf", "assertion"),
        ("v1", "steht er heute früh auf", "question"),
        ("verb_final", "dass er heute früh aufsteht", "embedded"),
    ] {
        let result = derive(
            &system,
            "Aufstehen",
            &[("subject", "er"), ("middle", "early")],
            Some(("clause", clause)),
        )
        .unwrap();
        clean(&result, surface);
        assert_eq!(
            result.token.construction_id,
            system
                .effective_language()
                .sign_named("Aufstehen")
                .unwrap()
                .id
        );
        assert_eq!(prag(&result, "prag.force"), Some(force));
        assert_eq!(
            result.token.sem.role("participant").unwrap().source.sign,
            "er"
        );
        assert_eq!(result.token.sem.role("time").unwrap().source.sign, "early");
        assert!(result
            .cases
            .iter()
            .any(|record| record.status == CaseBranchStatus::Matched));
        assert!(result.realization.branch.is_none());
        meanings.push(result.token.sem);
    }
    assert!(meanings.windows(2).all(|pair| pair[0] == pair[1]));
    let no_middle = derive(
        &system,
        "Aufstehen",
        &[("subject", "er")],
        Some(("clause", "v2")),
    )
    .unwrap();
    clean(&no_middle, "er steht auf");
    assert!(no_middle.token.sem.role("time").is_none());
    assert_eq!(before, system.effective_language().dump());
}

#[test]
fn german_inseparable_prefix_and_homographic_senses_are_not_conflated() {
    let system = compile(DE);
    for (clause, surface) in [
        ("v2", "er versteht es"),
        ("v1", "versteht er es"),
        ("verb_final", "dass er es versteht"),
    ] {
        let result = derive(
            &system,
            "Verstehen",
            &[("subject", "er"), ("object", "es")],
            Some(("clause", clause)),
        )
        .unwrap();
        clean(&result, surface);
        assert_eq!(
            result.token.sem.primary_sense().unwrap().gloss,
            "UNDERSTAND"
        );
    }
    for (clause, sep, fixed) in [
        ("v2", "er fährt das Schild um", "er umfährt das Schild"),
        (
            "verb_final",
            "dass er das Schild umfährt",
            "dass er das Schild umfährt",
        ),
    ] {
        let a = derive(
            &system,
            "UmfahrenKnockOver",
            &[("subject", "er"), ("object", "shield")],
            Some(("clause", clause)),
        )
        .unwrap();
        let b = derive(
            &system,
            "UmfahrenBypass",
            &[("subject", "er"), ("object", "shield")],
            Some(("clause", clause)),
        )
        .unwrap();
        clean(&a, sep);
        clean(&b, fixed);
        assert_ne!(a.token.construction_id, b.token.construction_id);
        assert_ne!(a.token.sem.primary_sense(), b.token.sem.primary_sense());
        assert_eq!(a.token.sem.role("theme"), b.token.sem.role("theme"));
    }
}

#[test]
fn german_stored_nonfinite_forms_preserve_member_identity_and_irregularity() {
    let system = compile(DE);
    for (sign, form, member, surface) in [
        ("AufstehenWord", "infinitive", "aufstehen_inf", "aufstehen"),
        (
            "AufstehenWord",
            "zu_infinitive",
            "aufstehen_zu",
            "aufzustehen",
        ),
        (
            "AufstehenWord",
            "participle",
            "aufstehen_part",
            "aufgestanden",
        ),
        ("VerstehenWord", "infinitive", "verstehen_inf", "verstehen"),
        (
            "VerstehenWord",
            "zu_infinitive",
            "verstehen_zu",
            "zu verstehen",
        ),
        (
            "VerstehenWord",
            "participle",
            "verstehen_part",
            "verstanden",
        ),
    ] {
        let result = derive(&system, sign, &[], Some(("form", form))).unwrap();
        clean(&result, surface);
        let predicate = result.token.sem.role("predicate").unwrap();
        assert_eq!(predicate.source.sign, member);
        assert_eq!(
            predicate.construction_id.as_ref(),
            Some(&system.effective_language().sign_named(member).unwrap().id)
        );
        assert!(result
            .occurrences
            .iter()
            .any(|record| record.slot_path == "member"));
    }
}

#[test]
fn german_auxiliaries_select_whole_typed_nonfinite_forms() {
    let system = compile(DE);
    for (sign, member, surface) in [
        (
            "AufstehenModal",
            "aufstehen_inf",
            "er muss heute früh aufstehen",
        ),
        (
            "AufstehenPerfect",
            "aufstehen_part",
            "er ist heute früh aufgestanden",
        ),
    ] {
        let result = derive(
            &system,
            sign,
            &[("subject", "er"), ("middle", "early")],
            None,
        )
        .unwrap();
        clean(&result, surface);
        assert_eq!(
            result.token.sem.role("predicate").unwrap().source.sign,
            member
        );
    }
    let modal = derive(&system, "AufstehenModal", &[("subject", "er")], None).unwrap();
    assert_eq!(modal.token.sem.field("modality"), Some("necessity"));
    let perfect = derive(&system, "AufstehenPerfect", &[("subject", "er")], None).unwrap();
    assert_eq!(perfect.token.sem.field("viewpoint"), Some("perfect"));
    for (sign, wrong) in [
        ("AufstehenModal", "aufstehen_zu"),
        ("AufstehenPerfect", "aufstehen_inf"),
    ] {
        let error = derive(
            &system,
            sign,
            &[("subject", "er"), ("predicate", wrong)],
            None,
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                SystemError::Construction(CxgError::CategoryMismatch { .. })
            ),
            "{error}"
        );
    }
}

#[test]
fn german_form_requests_cannot_be_bypassed_by_explicit_fillers() {
    let system = compile(DE);
    for (sign, wrong) in [
        ("AufstehenWord", "aufstehen_zu"),
        ("VerstehenWord", "verstehen_inf"),
    ] {
        let error = derive(
            &system,
            sign,
            &[("member", wrong)],
            Some(("form", "participle")),
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                SystemError::Construction(CxgError::SlotFeatureConflict { .. })
            ),
            "{error}"
        );
    }
    let invalid = derive(
        &system,
        "Aufstehen",
        &[("subject", "er")],
        Some(("clause", "joined")),
    )
    .unwrap_err();
    assert!(matches!(
        invalid,
        SystemError::DerivationFeatureOutOfDomain { .. }
    ));
    let missing = derive(&system, "Aufstehen", &[], Some(("clause", "v2"))).unwrap_err();
    assert!(matches!(
        missing,
        SystemError::Construction(CxgError::Unsaturated(_))
    ));
    assert!(derive(&system, "Aufstehen", &[("subject", "er")], None)
        .unwrap_err()
        .to_string()
        .contains("syn.clause"));
}

#[test]
fn mandarin_aspect_reduplication_and_final_le_have_observable_different_meaning() {
    let system = compile(ZH);
    let before = system.effective_language().dump();
    let mut results = Vec::new();
    for (expansion, surface, aspect, size, update) in [
        ("bare", "他洗澡", "unmarked", "unmarked", "unmarked"),
        (
            "perfective",
            "他洗了澡",
            "perfective",
            "unmarked",
            "unmarked",
        ),
        (
            "experiential",
            "他洗過澡",
            "experiential",
            "unmarked",
            "unmarked",
        ),
        ("aab", "他洗洗澡", "unmarked", "delimitative", "unmarked"),
        ("one_event", "他洗個澡", "unmarked", "one", "unmarked"),
        (
            "final_le",
            "他洗澡了",
            "unmarked",
            "unmarked",
            "new_situation",
        ),
    ] {
        let result = derive(
            &system,
            "XiZao",
            &[("actor", "ta")],
            Some(("expansion", expansion)),
        )
        .unwrap();
        clean(&result, surface);
        assert_eq!(
            result.token.construction_id,
            system.effective_language().sign_named("XiZao").unwrap().id
        );
        assert_eq!(result.token.sem.primary_sense().unwrap().gloss, "BATHE");
        assert_eq!(result.token.sem.role("agent").unwrap().source.sign, "ta");
        assert_eq!(result.token.sem.field("aspect"), Some(aspect));
        assert_eq!(result.token.sem.field("event_size"), Some(size));
        assert_eq!(prag(&result, "prag.update"), Some(update));
        assert!(result
            .cases
            .iter()
            .any(|record| record.status == CaseBranchStatus::Matched));
        assert!(result.realization.branch.is_none());
        results.push(result);
    }
    assert_ne!(results[0].token.sem, results[1].token.sem);
    assert_eq!(results[0].token.sem, results[5].token.sem);
    assert_ne!(results[0].token.prag, results[5].token.prag);
    assert_eq!(before, system.effective_language().dump());
}

#[test]
fn mandarin_participants_survive_internal_and_external_realization() {
    let system = compile(ZH);
    let mut help_meanings = Vec::new();
    for (frame, surface) in [
        ("for_beneficiary", "我給他幫忙"),
        ("internal_de", "我幫他的忙"),
    ] {
        let result = derive(
            &system,
            "BangMang",
            &[("actor", "wo"), ("beneficiary", "ta")],
            Some(("frame", frame)),
        )
        .unwrap();
        clean(&result, surface);
        assert_eq!(
            result.token.sem.role("beneficiary").unwrap().source.sign,
            "ta"
        );
        assert_eq!(
            result.token.construction_id,
            system
                .effective_language()
                .sign_named("BangMang")
                .unwrap()
                .id
        );
        help_meanings.push(result.token.sem);
    }
    assert_eq!(help_meanings[0], help_meanings[1]);
    for (frame, surface, size) in [
        ("with_partner", "我跟他見面", "unmarked"),
        ("one_meeting", "我見他一面", "one"),
        ("aab", "我跟他見見面", "delimitative"),
    ] {
        let result = derive(
            &system,
            "JianMian",
            &[("actor", "wo"), ("partner", "ta")],
            Some(("frame", frame)),
        )
        .unwrap();
        clean(&result, surface);
        assert_eq!(result.token.sem.field("event_size"), Some(size));
        assert_eq!(
            result.token.sem.role("coparticipant").unwrap().source.sign,
            "ta"
        );
    }
    for (sign, surface) in [("JianMianBare", "我們見面"), ("BangMangBare", "我們幫忙")] {
        let result = derive(&system, sign, &[("actor", "women")], None).unwrap();
        clean(&result, surface);
        assert_eq!(result.token.sem.roles.len(), 1);
    }
}

#[test]
fn mandarin_duration_and_event_count_are_typed_semantic_fillers() {
    let system = compile(ZH);
    let duration = derive(
        &system,
        "XiZaoDuration",
        &[("actor", "ta"), ("duration", "half_hour")],
        None,
    )
    .unwrap();
    clean(&duration, "他洗了半個小時的澡");
    assert_eq!(
        duration
            .token
            .sem
            .role("duration")
            .unwrap()
            .primary_sense()
            .unwrap()
            .gloss,
        "HALF_AN_HOUR"
    );
    assert_eq!(duration.token.sem.field("aspect"), Some("perfective"));
    let count = derive(
        &system,
        "JianMianCount",
        &[("actor", "wo"), ("partner", "ta"), ("count", "three_times")],
        None,
    )
    .unwrap();
    clean(&count, "我跟他見過三次面");
    assert_eq!(
        count.token.sem.role("frequency").unwrap().source.sign,
        "three_times"
    );
    assert_eq!(count.token.sem.field("aspect"), Some("experiential"));
    for wrong in ["ta", "three_times"] {
        let error = derive(
            &system,
            "XiZaoDuration",
            &[("actor", "ta"), ("duration", wrong)],
            None,
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                SystemError::Construction(CxgError::CategoryMismatch { .. })
            ),
            "{error}"
        );
    }
    let missing = derive(&system, "XiZaoDuration", &[("actor", "ta")], None).unwrap_err();
    assert!(matches!(
        missing,
        SystemError::Construction(CxgError::Unsaturated(_))
    ));
}

#[test]
fn mandarin_does_not_license_arbitrary_gaps_abab_or_postverbal_objects() {
    let system = compile(ZH);
    let invalid = derive(
        &system,
        "XiZao",
        &[("actor", "ta")],
        Some(("expansion", "abab")),
    )
    .unwrap_err();
    assert!(matches!(
        invalid,
        SystemError::DerivationFeatureOutOfDomain { .. }
    ));
    for slot in ["object", "gap"] {
        let invalid = derive(
            &system,
            "XiZao",
            &[("actor", "ta"), (slot, "wo")],
            Some(("expansion", "bare")),
        )
        .unwrap_err();
        assert!(matches!(
            invalid,
            SystemError::Construction(CxgError::UnknownSlot { .. })
        ));
    }
    for sign in ["JianMianBare", "BangMangBare"] {
        let invalid =
            derive(&system, sign, &[("actor", "wo"), ("object", "ta")], None).unwrap_err();
        assert!(matches!(
            invalid,
            SystemError::Construction(CxgError::UnknownSlot { .. })
        ));
    }
    assert!(derive(&system, "XiZao", &[("actor", "ta")], None)
        .unwrap_err()
        .to_string()
        .contains("syn.expansion"));
}

#[test]
fn both_sources_round_trip_and_canonical_sources_execute() {
    for (source, sign, arguments, feature, expected) in [
        (
            DE,
            "Aufstehen",
            vec![("subject", "er")],
            ("clause", "verb_final"),
            "dass er aufsteht",
        ),
        (
            ZH,
            "XiZao",
            vec![("actor", "ta")],
            ("expansion", "aab"),
            "他洗洗澡",
        ),
    ] {
        let canonical = Language::parse(source).unwrap().dump();
        assert_eq!(canonical, Language::parse(&canonical).unwrap().dump());
        clean(
            &derive(&compile(&canonical), sign, &arguments, Some(feature)).unwrap(),
            expected,
        );
    }
}
