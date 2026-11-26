use conlang_language::construction::{SlotFiller, SlotMap};
use conlang_language::{
    compile_system, CompiledSystem, DerivationContext, Dim, Language, SemanticDocumentV1,
    SignValue, SystemDerivation, SystemError,
};

const SOURCE: &str = include_str!("../../../tutorials/sem-prag-encoding/encoding.lang");

fn context(force: &str, register: &str, polarity: &str) -> DerivationContext {
    DerivationContext::new()
        .feature(Dim::Sem, "polarity", polarity)
        .feature(Dim::Prag, "force", force)
        .feature(Dim::Prag, "register", register)
}

fn derive(
    system: &CompiledSystem,
    force: &str,
    register: &str,
    polarity: &str,
) -> SystemDerivation {
    system
        .derive_with_context(
            "Give",
            &[
                SlotFiller::sign("subject", "speaker"),
                SlotFiller::sign("object", "book"),
            ],
            &SlotMap::identity(),
            context(force, register, polarity),
        )
        .unwrap()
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
fn same_surface_and_proposition_can_have_different_force() {
    let system = compile_system(Language::parse(SOURCE).unwrap()).unwrap();
    let assertion = derive(&system, "assertion", "neutral", "positive");
    let question = derive(&system, "question", "neutral", "positive");
    assert_eq!(assertion.surface, "agibo");
    assert_eq!(assertion.surface, question.surface);
    assert_eq!(assertion.token.sem, question.token.sem);
    assert_eq!(
        assertion.token.construction_id,
        question.token.construction_id
    );
    assert_eq!(prag(&assertion, "prag.commitment"), Some("asserted"));
    assert_eq!(prag(&question, "prag.commitment"), Some("unasserted"));
    assert_eq!(
        assertion.token.sem.role("agent").unwrap().source.sign,
        "speaker"
    );
    let theme = assertion.token.sem.role("theme").unwrap();
    assert_eq!(theme.source.sign, "book");
    assert_eq!(theme.senses.len(), 2);
    assert_eq!(theme.edges.len(), 1);
    assert!(assertion.token.sem.role("recipient").is_none());
}

#[test]
fn register_changes_realization_while_polarity_changes_proposition() {
    let system = compile_system(Language::parse(SOURCE).unwrap()).unwrap();
    let base = derive(&system, "assertion", "neutral", "positive");
    let polite = derive(&system, "assertion", "respectful", "positive");
    assert_eq!(polite.surface, "paagibo");
    assert_eq!(base.token.sem, polite.token.sem);
    assert_eq!(base.token.construction_id, polite.token.construction_id);
    let negative = derive(&system, "assertion", "neutral", "negative");
    assert_ne!(base.token.sem, negative.token.sem);
    assert_eq!(negative.token.sem.field("polarity"), Some("negative"));
    assert_eq!(prag(&negative, "prag.content-polarity"), Some("negative"));
    assert_eq!(prag(&negative, "prag.commitment"), Some("asserted"));
    assert!(negative.rules.iter().any(|entry| entry
        .record
        .self_reads
        .iter()
        .any(|read| read.dim == Dim::Sem && read.path == "polarity")));
    let repeated = derive(&system, "assertion", "neutral", "positive");
    assert_eq!(base.token, repeated.token);
    assert_eq!(base.surface, repeated.surface);
}

#[test]
fn embedding_keeps_inner_semantics_and_separate_pragmatic_scope() {
    let system = compile_system(Language::parse(SOURCE).unwrap()).unwrap();
    let question = derive(&system, "question", "neutral", "positive");
    let report = system
        .derive_with_context(
            "Report",
            &[SlotFiller::token("content", &question.token)],
            &SlotMap::identity(),
            DerivationContext::new()
                .feature(Dim::Prag, "force", "assertion")
                .feature(Dim::Prag, "register", "neutral"),
        )
        .unwrap();
    assert_eq!(report.surface, "sagibo");
    assert_eq!(report.token.sem.role("content"), Some(&question.token.sem));
    assert_eq!(prag(&report, "prag.commitment"), Some("asserted"));
    assert_eq!(prag(&question, "prag.commitment"), Some("unasserted"));
    assert!(report.token.fillers[0]
        .prag
        .iter()
        .any(|(key, value)| key == "prag.force" && value == "question"));
}

#[test]
fn authoring_round_trip_preserves_execution_and_semantic_export() {
    // Nominal type identity travels with the source sidecar. Reimporting bare
    // source creates fresh ephemeral IDs and is not an identity round trip.
    let source =
        conlang_language::LanguageDocument::import_new_root(SOURCE, "sem-prag:roundtrip").unwrap();
    let (canonical, identities) = source.dump_pair().unwrap();
    assert_eq!(Language::parse(&canonical).unwrap().dump(), canonical);
    let restored = conlang_language::LanguageDocument::open(&canonical, &identities).unwrap();
    let before = derive(
        &compile_system(source.language().clone()).unwrap(),
        "question",
        "respectful",
        "negative",
    );
    let after = derive(
        &compile_system(restored.language().clone()).unwrap(),
        "question",
        "respectful",
        "negative",
    );
    assert_eq!(before.surface, after.surface);
    assert_eq!(before.token.sem, after.token.sem);
    assert_eq!(before.token.prag, after.token.prag);
    let document = SemanticDocumentV1::from_sem_node(&after.token.sem);
    let json = document.to_json().unwrap();
    assert_eq!(
        SemanticDocumentV1::from_json(&json)
            .unwrap()
            .root
            .into_sem_node(),
        after.token.sem
    );
}

#[test]
fn invalid_context_and_role_filler_are_rejected() {
    let system = compile_system(Language::parse(SOURCE).unwrap()).unwrap();
    let fillers = [
        SlotFiller::sign("subject", "speaker"),
        SlotFiller::sign("object", "book"),
    ];
    for ctx in [
        context("command", "neutral", "positive"),
        context("assertion", "casual", "positive"),
        context("assertion", "neutral", "uncertain"),
    ] {
        assert!(matches!(
            system.derive_with_context("Give", &fillers, &SlotMap::identity(), ctx),
            Err(SystemError::DerivationFeatureOutOfDomain { .. })
        ));
    }
    let typo =
        context("assertion", "neutral", "positive").feature(Dim::Prag, "foorce", "assertion");
    assert!(matches!(
        system.derive_with_context("Give", &fillers, &SlotMap::identity(), typo),
        Err(SystemError::UndeclaredDerivationFeature { dim: Dim::Prag, .. })
    ));
    assert!(system
        .derive_with_context(
            "Give",
            &fillers,
            &SlotMap::identity(),
            DerivationContext::new()
        )
        .is_err());
    let contradiction =
        context("assertion", "neutral", "positive").feature(Dim::Prag, "commitment", "unasserted");
    assert!(matches!(
        system.derive_with_context("Give", &fillers, &SlotMap::identity(), contradiction),
        Err(SystemError::DerivationFeatureConflict { dim: Dim::Prag, .. })
    ));
    let phon =
        context("assertion", "neutral", "positive").feature(Dim::Phon, "register", "neutral");
    assert!(matches!(
        system.derive_with_context("Give", &fillers, &SlotMap::identity(), phon),
        Err(SystemError::UnsupportedFeatureDimension { dim: Dim::Phon })
    ));
    assert!(system
        .derive_with_context(
            "Give",
            &[
                SlotFiller::sign("subject", "book"),
                SlotFiller::sign("object", "speaker")
            ],
            &SlotMap::identity(),
            context("assertion", "neutral", "positive"),
        )
        .is_err());
}

#[test]
fn stored_sign_application_and_recontextualization_keep_pragmatic_constraints() {
    let system = compile_system(Language::parse(SOURCE).unwrap()).unwrap();
    let ctx = context("question", "respectful", "positive");
    let stored = system.evaluate_sign_with_context("Give", &ctx).unwrap();
    assert_eq!(
        stored
            .sign
            .project(Dim::Prag, &system.ontology)
            .get("prag.commitment"),
        Some("unasserted")
    );
    let applied = system
        .apply_arguments(
            &SignValue::Stored(stored),
            &[
                SlotFiller::sign("subject", "speaker"),
                SlotFiller::sign("object", "book"),
            ],
        )
        .unwrap();
    let token = applied.token().unwrap();
    let (repeated, _) = system.recontextualize_token(token, &ctx).unwrap();
    assert_eq!(repeated.prag, token.prag);
    assert_eq!(repeated.sem, token.sem);
    let conflicting = DerivationContext::new().feature(Dim::Prag, "force", "assertion");
    assert!(matches!(
        system.recontextualize_token(token, &conflicting),
        Err(SystemError::DerivationFeatureConflict { dim: Dim::Prag, .. })
    ));
    assert!(matches!(
        system.evaluate_sign_with_context("Give", &context("command", "neutral", "positive")),
        Err(SystemError::DerivationFeatureOutOfDomain { dim: Dim::Prag, .. })
    ));
}

#[test]
fn pragmatic_typed_case_writes_the_token_projection() {
    let source = SOURCE.replace(
        "commitment => asserted / $self.prag.force == assertion\n                else commitment => unasserted",
        "commitment =\n                case $self.prag.force:\n                    == assertion:\n                        asserted\n                    base:\n                        unasserted",
    );
    assert_ne!(source, SOURCE);
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    for (force, expected) in [("assertion", "asserted"), ("question", "unasserted")] {
        let result = derive(&system, force, "neutral", "positive");
        assert_eq!(prag(&result, "prag.commitment"), Some(expected));
    }
}

#[test]
fn downward_syn_constraints_rebuild_filler_without_losing_pragmatic_input() {
    let source = SOURCE.replace(
        "trait EncodingTransfer:\n",
        "trait EncodingTransfer:\n    syn:\n        feature:\n            case = enum(nominative, accusative)?\n",
    ).replace(
        "            content [EncodingTransfer]\n    sem:",
        "            content [EncodingTransfer]\n        slot_features:\n            content.case = accusative\n    sem:",
    );
    assert!(source.contains("content.case = accusative"));
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    let inner = derive(&system, "question", "respectful", "negative");
    let outer = system
        .derive_with_context(
            "Report",
            &[SlotFiller::token("content", &inner.token)],
            &SlotMap::identity(),
            DerivationContext::new()
                .feature(Dim::Prag, "force", "assertion")
                .feature(Dim::Prag, "register", "neutral"),
        )
        .unwrap();
    let filler = &outer.token.fillers[0];
    assert_eq!(filler.scalar(Dim::Syn, "case"), Some("accusative"));
    assert_eq!(filler.scalar(Dim::Prag, "force"), Some("question"));
    assert_eq!(filler.scalar(Dim::Prag, "register"), Some("respectful"));
    assert_eq!(filler.scalar(Dim::Prag, "commitment"), Some("unasserted"));
    assert_eq!(
        filler.scalar(Dim::Prag, "content-polarity"),
        Some("negative")
    );
    assert_eq!(outer.surface, "spaagibo");
    assert!(outer
        .occurrences
        .iter()
        .any(|record| record.slot_path == "content" && record.reevaluated));
    assert!(!inner.token.syn.iter().any(|(key, _)| key == "syn.case"));
}
