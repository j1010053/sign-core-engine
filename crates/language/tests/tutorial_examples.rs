use conlang_language::construction::{SlotFiller, SlotMap};
use conlang_language::{check_language, compile_system, DerivationContext, Dim, Language};

const FIXTURE: &str = include_str!("fixtures/tutorial_complete.lang");
const TUTORIAL: &str = include_str!("../../../tutorials/共時lang語法教學_v1.md");
const ADVANCED: &str = include_str!("../../../tutorials/lang進階撰寫教學.md");
const PARADIGM: &str = include_str!("../../../tutorials/Paradigm與SignApplication教學.md");

const COURSE_CHECKPOINTS: [&str; 9] = [
    include_str!("../../../tutorials/my-language/00-first-word.lang"),
    include_str!("../../../tutorials/my-language/01-lexicon-and-categories.lang"),
    include_str!("../../../tutorials/my-language/02-phrases.lang"),
    include_str!("../../../tutorials/my-language/03-features.lang"),
    include_str!("../../../tutorials/my-language/04-realization.lang"),
    include_str!("../../../tutorials/my-language/05-paradigm.lang"),
    include_str!("../../../tutorials/my-language/06-clause-meaning.lang"),
    include_str!("../../../tutorials/my-language/07-constraints.lang"),
    include_str!("../../../tutorials/my-language/08-reuse-and-branches.lang"),
];

fn tagged_lang_example(name: &str) -> String {
    let marker = format!("<!-- conlang-test: {name} -->");
    let source = [TUTORIAL, ADVANCED, PARADIGM]
        .into_iter()
        .find(|source| source.contains(&marker))
        .unwrap_or_else(|| panic!("missing tutorial example {name:?}"));
    let normalized = source.replace("\r\n", "\n").replace('\r', "\n");
    let after = normalized
        .split_once(&marker)
        .unwrap_or_else(|| panic!("missing tutorial example {name:?}"))
        .1;
    after
        .split_once("```lang\n")
        .unwrap()
        .1
        .split_once("\n```")
        .unwrap()
        .0
        .to_owned()
}

fn with_readback(tag: &str) -> conlang_language::CompiledSystem {
    let source = format!(
        "{}\n{}",
        tagged_lang_example(tag),
        tagged_lang_example("readback")
    );
    compile_system(Language::parse(&source).unwrap()).unwrap()
}

fn readback(
    system: &conlang_language::CompiledSystem,
    sign: &str,
) -> conlang_language::SystemDerivation {
    system
        .derive(
            "Readback",
            &[SlotFiller::sign("item", sign)],
            &SlotMap::identity(),
        )
        .unwrap()
}

fn tagged_complete_example() -> String {
    tagged_lang_example("tutorial-complete")
}

#[test]
fn course_edits_never_remove_an_already_taught_definition() {
    for stage in 1..COURSE_CHECKPOINTS.len() {
        let previous = Language::parse(COURSE_CHECKPOINTS[stage - 1]).unwrap();
        let next = Language::parse(COURSE_CHECKPOINTS[stage]).unwrap();
        for sign in &previous.signs {
            assert!(
                next.sign_named(&sign.name).is_some(),
                "stage {stage} removed or renamed sign {:?}",
                sign.name
            );
        }
        for trait_def in &previous.traits {
            assert!(
                next.trait_named(&trait_def.name).is_some(),
                "stage {stage} removed or renamed trait {:?}",
                trait_def.name
            );
        }
        for paradigm in &previous.paradigms {
            assert!(
                next.paradigm_named(&paradigm.name).is_some(),
                "stage {stage} removed or renamed paradigm {:?}",
                paradigm.name
            );
        }
    }
}

#[test]
fn course_checkpoints_remain_executable_as_the_language_grows() {
    for (stage, source) in COURSE_CHECKPOINTS.iter().enumerate() {
        let language = Language::parse(source)
            .unwrap_or_else(|error| panic!("course checkpoint {stage} must parse: {error}"));
        let report = check_language(&language);
        assert!(
            !report.has_errors(),
            "course checkpoint {stage} must validate: {:?}",
            report.diagnostics()
        );
        let system = compile_system(language)
            .unwrap_or_else(|error| panic!("course checkpoint {stage} must compile: {error:?}"));
        // Every checkpoint must retain every previously taught operation.
        assert_eq!(
            system
                .derive(
                    "Word",
                    &[SlotFiller::sign("item", "dog")],
                    &SlotMap::identity(),
                )
                .unwrap()
                .surface,
            "dog",
            "stage {stage} regressed the stage-0 Word operation"
        );

        if stage >= 1 {
            assert_eq!(
                system
                    .derive(
                        "NounWord",
                        &[SlotFiller::sign("item", "cat")],
                        &SlotMap::identity(),
                    )
                    .unwrap()
                    .surface,
                "cat"
            );
            assert!(system
                .derive(
                    "NounWord",
                    &[SlotFiller::sign("item", "run")],
                    &SlotMap::identity(),
                )
                .is_err());
        }

        if stage >= 2 {
            assert_eq!(
                system
                    .derive(
                        "Pair",
                        &[
                            SlotFiller::sign("first", "dog"),
                            SlotFiller::sign("second", "cat"),
                        ],
                        &SlotMap::identity(),
                    )
                    .unwrap()
                    .surface,
                "dog cat"
            );
        }

        if stage >= 3 {
            let plural = system
                .derive(
                    "NounPhrase",
                    &[SlotFiller::sign("head", "cat")],
                    &SlotMap::identity(),
                )
                .unwrap();
            assert_eq!(plural.surface, "cat");
            assert!(plural
                .token
                .syn
                .iter()
                .any(|(path, value)| path == "syn.number" && value == "plural"));
        }

        if stage >= 4 {
            for (number, expected) in [("singular", "cat"), ("plural", "cet")] {
                let form = system
                    .derive_with_context(
                        "InflectedNounPhrase",
                        &[SlotFiller::sign("head", "cat")],
                        &SlotMap::identity(),
                        DerivationContext::new().feature(Dim::Syn, "number", number),
                    )
                    .unwrap();
                assert_eq!(form.surface, expected);
                assert!(form
                    .token
                    .syn
                    .iter()
                    .any(|(path, value)| path == "syn.number" && value == number));
                if number == "plural" {
                    assert_eq!(form.realization.input.as_str(), "cet");
                    assert!(form.realization.branch.is_some());
                }
            }
        }

        if stage >= 5 {
            let first = system
                .derive(
                    "CopularClause",
                    &[SlotFiller::sign("subject", "CourseFirstSubject")],
                    &SlotMap::identity(),
                )
                .unwrap();
            assert_eq!(first.surface, "i am");

            for (head, expected, member) in [("dog", "dog is", "is"), ("cat", "cet are", "are")] {
                let number = if head == "cat" { "plural" } else { "singular" };
                let subject = system
                    .derive_with_context(
                        "InflectedNounPhrase",
                        &[SlotFiller::sign("head", head)],
                        &SlotMap::identity(),
                        DerivationContext::new().feature(Dim::Syn, "number", number),
                    )
                    .unwrap();
                let clause = system
                    .derive(
                        "CopularClause",
                        &[SlotFiller::token("subject", &subject.token)],
                        &SlotMap::identity(),
                    )
                    .unwrap();
                assert_eq!(clause.surface, expected);
                assert!(clause.cases.iter().any(|record| record
                    .paradigm
                    .as_ref()
                    .is_some_and(|trace| trace.member == member)));
            }
        }

        if stage >= 6 {
            let subject = system
                .derive_with_context(
                    "InflectedNounPhrase",
                    &[SlotFiller::sign("head", "dog")],
                    &SlotMap::identity(),
                    DerivationContext::new().feature(Dim::Syn, "number", "singular"),
                )
                .unwrap();
            let clause = system
                .derive(
                    "Clause",
                    &[
                        SlotFiller::token("subject", &subject.token),
                        SlotFiller::sign("predicate", "run"),
                    ],
                    &SlotMap::identity(),
                )
                .unwrap();
            assert_eq!(clause.surface, "dog run");
            assert!(clause
                .token
                .sem
                .roles
                .iter()
                .any(|(role, _)| role == "agent"));
            let occurrence = clause
                .occurrences
                .iter()
                .find(|record| record.slot_path == "subject")
                .unwrap();
            assert!(occurrence.reevaluated);
            assert!(occurrence.constraints.iter().any(|(dim, path, value)| {
                *dim == Dim::Syn && path == "case" && value == "nominative"
            }));
        }

        if stage >= 7 {
            let plural = system
                .derive_with_context(
                    "InflectedNounPhrase",
                    &[SlotFiller::sign("head", "cat")],
                    &SlotMap::identity(),
                    DerivationContext::new().feature(Dim::Syn, "number", "plural"),
                )
                .unwrap();
            let error = system
                .derive(
                    "Clause",
                    &[
                        SlotFiller::token("subject", &plural.token),
                        SlotFiller::sign("predicate", "run"),
                    ],
                    &SlotMap::identity(),
                )
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("constraint") || error.contains("equal"),
                "{error}"
            );
        }

        if stage >= 8 {
            assert!(source.contains("belongs CourseClause<CourseNoun, CoursePredicate>"));
            let subject = system
                .derive_with_context(
                    "InflectedNounPhrase",
                    &[SlotFiller::sign("head", "dog")],
                    &SlotMap::identity(),
                    DerivationContext::new().feature(Dim::Syn, "number", "singular"),
                )
                .unwrap();
            let refactored = system
                .derive(
                    "Clause",
                    &[
                        SlotFiller::token("subject", &subject.token),
                        SlotFiller::sign("predicate", "run"),
                    ],
                    &SlotMap::identity(),
                )
                .unwrap();
            assert_eq!(refactored.surface, "dog run");
            assert!(refactored
                .token
                .syn
                .iter()
                .any(|(path, value)| path == "syn.clause_kind" && value == "finite"));
            let result = system
                .derive(
                    "CourseWhen",
                    &[SlotFiller::sign("input", "dog")],
                    &SlotMap::identity(),
                )
                .unwrap();
            assert_eq!(result.surface, "dog");
            assert!(result
                .token
                .syn
                .iter()
                .any(|(path, value)| path == "syn.outcome" && value == "second"));

            for (variant, expected) in [("left", "la"), ("right", "ra")] {
                let selected = system
                    .evaluate_paradigm(
                        "CourseForm",
                        &DerivationContext::new().feature(Dim::Syn, "variant", variant),
                    )
                    .unwrap()
                    .value;
                assert!(selected.has_free_variables());
                assert_eq!(selected.residual_parameters()[0].name, "value");
                let completed = system
                    .apply_arguments(&selected, &[SlotFiller::sign("value", "CourseAtom")])
                    .unwrap();
                assert!(completed.is_saturated());
                let output = system
                    .derive(
                        "CourseOutput",
                        &[SlotFiller::token("item", completed.token().unwrap())],
                        &SlotMap::identity(),
                    )
                    .unwrap();
                assert_eq!(output.surface, expected);
            }
        }
    }
}

#[test]
fn documented_complete_grammar_is_the_compiled_fixture() {
    let documented = tagged_complete_example();
    assert_eq!(
        Language::parse(&documented).unwrap().dump(),
        Language::parse(FIXTURE).unwrap().dump()
    );
    compile_system(Language::parse(&documented).unwrap()).unwrap();
}

#[test]
fn documented_bundle_match_is_executable() {
    let language = Language::parse(&tagged_lang_example("bundle-match")).unwrap();
    let system = compile_system(language).unwrap();
    let context = DerivationContext::new()
        .feature(Dim::Syn, "tense", "present")
        .feature(Dim::Syn, "person", "third")
        .feature(Dim::Syn, "number", "singular");
    let evaluated = system
        .evaluate_sign_with_context("TutorialCopulaChoice", &context)
        .unwrap();
    assert_eq!(
        evaluated
            .sign
            .project(Dim::Syn, &system.ontology)
            .get("syn.form"),
        Some("is")
    );
}

#[test]
fn documented_paradigm_autofill_selects_a_real_member_sign() {
    let language = Language::parse(&tagged_lang_example("paradigm-deferred-autofill")).unwrap();
    let expected = language.sign_named("is").unwrap().id.clone();
    let system = compile_system(language).unwrap();
    let derivation = system
        .derive(
            "TutorialCopularClause",
            &[SlotFiller::sign("subject", "TutorialThirdSubject")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(derivation.surface, "subject is");
    assert!(derivation.cases.iter().any(|record| {
        record.status == conlang_language::system::CaseBranchStatus::Matched
            && record
                .paradigm
                .as_ref()
                .is_some_and(|trace| trace.member == "is" && trace.member_sign_id == expected)
    }));
}

#[test]
fn documented_parameter_scope_and_narrower_bound_are_valid() {
    let language = Language::parse(&tagged_lang_example("parameterized-trait-scope")).unwrap();
    let report = check_language(&language);
    assert!(
        !report.has_errors(),
        "documented generic trait should validate: {:?}",
        report.diagnostics()
    );
}

#[test]
fn documented_unknown_categories_are_not_implicit_parameters() {
    let language =
        Language::parse(&tagged_lang_example("parameterized-trait-invalid-scope")).unwrap();
    let report = check_language(&language);
    let codes = report
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect::<Vec<_>>();
    assert!(codes.contains(&"SLOT_UNKNOWN_CATEGORY"), "{codes:?}");
    assert!(codes.contains(&"ROLE_UNKNOWN_CONSTRAINT"), "{codes:?}");
}

#[test]
fn documented_unbounded_forwarding_is_rejected() {
    let language =
        Language::parse(&tagged_lang_example("parameterized-trait-invalid-bound")).unwrap();
    let report = check_language(&language);
    assert!(
        report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "TYPE_PARAM_BOUND_VIOLATION"),
        "documented invalid bound forwarding should be rejected: {:?}",
        report.diagnostics()
    );
}

#[test]
fn tutorial_recursive_occurrence_is_four_dimensional_and_deterministic() {
    let system = compile_system(Language::parse(FIXTURE).unwrap()).unwrap();
    let np = system
        .derive_with_context(
            "TutorialNP",
            &[SlotFiller::sign("stem", "dog")],
            &SlotMap::identity(),
            DerivationContext::new().feature(Dim::Syn, "number", "plural"),
        )
        .unwrap();
    assert_eq!(np.surface, "dogs");

    let derive_clause = || {
        system.derive(
            "TutorialClause",
            &[
                SlotFiller::token("subject", &np.token),
                SlotFiller::sign("predicate", "run"),
            ],
            &SlotMap::identity(),
        )
    };
    let first = derive_clause().unwrap();
    let second = derive_clause().unwrap();
    assert_eq!(first.surface, "dogs run");
    assert_eq!(first.surface, second.surface);
    assert_eq!(first.token.syn, second.token.syn);
    assert_eq!(first.token.sem, second.token.sem);
    assert_eq!(first.token.prag, second.token.prag);
    assert_eq!(first.token.construction_id, second.token.construction_id);

    let subject = first
        .token
        .fillers
        .iter()
        .find(|snapshot| snapshot.slot == "subject")
        .unwrap();
    assert_eq!(subject.scalar(Dim::Syn, "number"), Some("plural"));
    assert_eq!(subject.scalar(Dim::Syn, "case"), Some("nominative"));
    assert_eq!(
        subject.scalar(Dim::Sem, "interpreted_case"),
        Some("nominative")
    );
    assert_eq!(
        subject.scalar(Dim::Prag, "discourse_case"),
        Some("nominative")
    );
    assert!(first
        .token
        .sem
        .roles
        .iter()
        .any(|(role, _)| role == "agent"));
    let occurrence = first
        .occurrences
        .iter()
        .find(|record| record.slot_path == "subject")
        .unwrap();
    assert!(occurrence.reevaluated);
    assert_eq!(occurrence.realization.as_deref(), Some("dogs"));
    assert!(!occurrence.committed_rules.is_empty());
}

#[test]
fn introductory_examples_declare_their_fields_and_execute() {
    let first = with_readback("first-sign");
    assert_eq!(readback(&first, "dog").surface, "dog");
    assert_eq!(
        first
            .evaluate_sign("dog")
            .unwrap()
            .sign
            .project(Dim::Sem, &first.ontology)
            .get("sem.kind"),
        Some("canine")
    );
    for (tag, sign, dim, field, expected) in [
        (
            "enum-feature",
            "plural-dog",
            Dim::Sem,
            "sem.count",
            "plural",
        ),
        ("then-rule", "TutorialRule", Dim::Syn, "syn.checked", "yes"),
    ] {
        let system = compile_system(Language::parse(&tagged_lang_example(tag)).unwrap()).unwrap();
        assert_eq!(
            system
                .evaluate_sign(sign)
                .unwrap()
                .sign
                .project(dim, &system.ontology)
                .get(field),
            Some(expected)
        );
    }
}

#[test]
fn introductory_fragments_work_with_their_documented_prerequisites() {
    let prelude = format!(
        "Symbol s\n{}\n{}\nsign nominal:\n    belongs TutorialNominal\n    phon:\n        /dog/\n",
        tagged_lang_example("first-sign"),
        tagged_lang_example("enum-feature")
    );
    for (tag, construction, fillers, expected) in [
        (
            "slots-occurrence",
            "TutorialClause",
            vec![SlotFiller::sign("subject", "nominal")],
            "dog",
        ),
        (
            "semantic-roles",
            "TutorialGiving",
            vec![
                SlotFiller::sign("giver", "dog"),
                SlotFiller::sign("gift", "dog"),
            ],
            "dog dog",
        ),
        (
            "template-realization",
            "TutorialNP",
            vec![SlotFiller::sign("stem", "nominal")],
            "dogs",
        ),
    ] {
        let source = format!("{prelude}\n{}", tagged_lang_example(tag));
        let system = compile_system(Language::parse(&source).unwrap()).unwrap();
        let context = if construction == "TutorialNP" {
            DerivationContext::new().feature(Dim::Syn, "number", "plural")
        } else {
            DerivationContext::new()
        };
        let result = system
            .derive_with_context(construction, &fillers, &SlotMap::identity(), context)
            .unwrap();
        assert_eq!(result.surface.trim(), expected, "{tag}");
        if construction == "TutorialClause" {
            assert_eq!(
                result.token.fillers[0].scalar(Dim::Syn, "case"),
                Some("nominative")
            );
        }
        if construction == "TutorialGiving" {
            assert_eq!(result.token.sem.roles.len(), 2);
        }
    }
}

#[test]
fn advanced_documented_examples_have_stable_canonical_forms() {
    for tag in [
        "candidate-narrowing",
        "frozen-when",
        "binary-constraints",
        "realization-rules",
        "global-phonology",
        "sense-network",
        "indexed-mount",
    ] {
        let source = tagged_lang_example(tag);
        let dump = Language::parse(&source).unwrap().dump();
        assert_eq!(Language::parse(&dump).unwrap().dump(), dump, "{tag}");
        compile_system(Language::parse(&dump).unwrap()).unwrap();
    }
}

#[test]
fn documented_candidates_narrow_locally_and_reject_conflicts() {
    let system =
        compile_system(Language::parse(&tagged_lang_example("candidate-narrowing")).unwrap())
            .unwrap();
    let before = system.language().dump();
    for (construction, expected) in [("SingularNP", "singular"), ("PluralNP", "plural")] {
        let result = system
            .derive(
                construction,
                &[SlotFiller::sign("item", "fish")],
                &SlotMap::identity(),
            )
            .unwrap();
        assert_eq!(result.surface, "a");
        assert_eq!(
            result.token.fillers[0].scalar(Dim::Syn, "number"),
            Some(expected)
        );
        assert!(result.occurrences[0].reevaluated);
    }
    assert!(system
        .derive(
            "PluralNP",
            &[SlotFiller::sign("item", "one")],
            &SlotMap::identity()
        )
        .is_err());
    assert_eq!(system.language().dump(), before);
    assert_eq!(
        system
            .effective_language()
            .sign_named("fish")
            .unwrap()
            .project(Dim::Syn, &system.ontology)
            .get("syn.number"),
        Some("singular | plural")
    );
}

#[test]
fn documented_when_freezes_guards_and_feeds_later_dimensions() {
    let source = tagged_lang_example("frozen-when");
    for (source, expected) in [
        (source.clone(), "second"),
        (source.replace("trigger = on", "trigger = off"), "fallback"),
    ] {
        let source = format!("{source}\n{}", tagged_lang_example("readback"));
        let system = compile_system(Language::parse(&source).unwrap()).unwrap();
        let result = system
            .derive(
                "cumulative",
                &[SlotFiller::sign("input", "seed")],
                &SlotMap::identity(),
            )
            .unwrap();
        assert_eq!(result.surface, "a");
        let syn = |key: &str| {
            result
                .token
                .syn
                .iter()
                .find(|(path, _)| path == key)
                .map(|(_, value)| value.as_str())
        };
        assert_eq!(syn("syn.leaked"), Some("no"));
        assert_eq!(syn("syn.outcome"), Some(expected));
        assert_eq!(
            result
                .token
                .sem
                .features
                .get("selected")
                .map(String::as_str),
            Some(expected)
        );
        assert_eq!(
            result
                .token
                .prag
                .iter()
                .find(|(path, _)| path == "prag.reported")
                .map(|(_, value)| value.as_str()),
            Some(expected)
        );
        let nested = system
            .derive(
                "Readback",
                &[SlotFiller::token("item", &result.token)],
                &SlotMap::identity(),
            )
            .unwrap();
        assert_eq!(nested.surface, "a");
        for (dim, feature) in [
            (Dim::Syn, "outcome"),
            (Dim::Sem, "selected"),
            (Dim::Prag, "reported"),
        ] {
            assert_eq!(nested.token.fillers[0].scalar(dim, feature), Some(expected));
        }
    }
}

#[test]
fn documented_be_selection_matrix_and_explicit_override() {
    let system = compile_system(
        Language::parse(&tagged_lang_example("paradigm-deferred-autofill")).unwrap(),
    )
    .unwrap();
    for (tense, person, number, member) in [
        ("present", "first", "singular", "am"),
        ("present", "third", "singular", "is"),
        ("present", "third", "plural", "are"),
        ("past", "third", "singular", "be"),
    ] {
        let selected = system
            .evaluate_paradigm(
                "TutorialBE",
                &DerivationContext::new()
                    .feature(Dim::Syn, "tense", tense)
                    .feature(Dim::Syn, "person", person)
                    .feature(Dim::Syn, "number", number),
            )
            .unwrap();
        assert_eq!(
            selected.value.sign_id(),
            &system.language().sign_named(member).unwrap().id
        );
        assert!(selected.cases.iter().any(|record| record
            .paradigm
            .as_ref()
            .is_some_and(|trace| trace.member == member)));
    }
    let result = system
        .derive(
            "TutorialCopularClause",
            &[
                SlotFiller::sign("subject", "TutorialThirdSubject"),
                SlotFiller::sign("copula", "be"),
            ],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(result.surface, "subject be");
}

#[test]
fn documented_parameterized_paradigm_forwards_and_preserves_partial_identity() {
    let source = tagged_lang_example("paradigm-parameterized");
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    let dump = system.language().dump();
    assert_eq!(Language::parse(&dump).unwrap().dump(), dump);
    for (variant, member, expected) in [("left", "left_form", "la"), ("right", "right_form", "ra")]
    {
        let context = DerivationContext::new().feature(Dim::Syn, "variant", variant);
        let selected = system.evaluate_paradigm("FORM", &context).unwrap().value;
        assert!(selected.has_free_variables());
        assert_eq!(selected.residual_parameters()[0].name, "value");
        let completed = system
            .apply_arguments(&selected, &[SlotFiller::sign("value", "atom")])
            .unwrap();
        assert!(completed.is_saturated());
        assert!(selected.has_free_variables());
        assert_eq!(
            completed.sign_id(),
            &system.language().sign_named(member).unwrap().id
        );
        let result = system
            .derive(
                "output",
                &[SlotFiller::token("item", completed.token().unwrap())],
                &SlotMap::identity(),
            )
            .unwrap();
        assert_eq!(result.surface, expected);
        let forwarded = system
            .derive_with_context(
                "chooser",
                &[SlotFiller::sign("value", "atom")],
                &SlotMap::identity(),
                context,
            )
            .unwrap();
        assert_eq!(forwarded.surface, expected);
        assert_eq!(forwarded.token.construction_id, *completed.sign_id());
    }
    assert_eq!(system.language().dump(), dump);
}

#[test]
fn documented_paradigm_rejects_missing_base_and_incompatible_members() {
    let source = tagged_lang_example("paradigm-parameterized");
    assert!(Language::parse(&source.replace("        base: right_form()\n", "")).is_err());
    assert!(Language::parse(&source.replace("base: right_form()", "base:")).is_err());
    let broken = source.replace("sign right_form:\n    syn:\n        slots:\n            value [TutorialValue]", "sign right_form:\n    syn:\n        slots:\n            value [TutorialValue]\n            extra [TutorialValue]");
    let report = check_language(&Language::parse(&broken).unwrap());
    assert!(report
        .diagnostics()
        .iter()
        .any(|item| item.code == "PARADIGM_MEMBER_SIGNATURE_MISMATCH"));
}

/// Characterizes a current limitation, not the desired parity contract.
#[test]
fn documented_stored_when_limit_is_visible_in_the_full_filler_path() {
    let source = tagged_lang_example("frozen-when")
        .replace("        slots:\n            input [*]\n", "")
        .replace("/{$slot.input}/", "/a/");
    let source = format!("{source}\n{}", tagged_lang_example("readback"));
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    let result = readback(&system, "cumulative");
    let filler = &result.token.fillers[0];
    for (dim, feature) in [
        (Dim::Syn, "outcome"),
        (Dim::Sem, "selected"),
        (Dim::Prag, "reported"),
    ] {
        assert_eq!(filler.scalar(dim, feature), Some("base"));
    }
    assert_eq!(result.surface, "a");
}

#[test]
fn documented_slot_mapping_fixture_reaches_full_derivation() {
    let source = include_str!("fixtures/synchronic_complete.lang")
        .replace("Symbol d\n", "Symbol d\nClass vowel {a}\n");
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    let result = system
        .derive(
            "NP",
            &[SlotFiller::sign("nucleus", "dog")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(result.surface, "ad");
    assert!(result.token.is_saturated());
    assert_eq!(
        result.token.sem.role("profile").unwrap().field("concept"),
        Some("DOG")
    );
    assert_eq!(result.token.provenance.fillers.len(), 2);
}

#[test]
fn documented_constraints_check_values_order_and_required_fillers() {
    let source = tagged_lang_example("binary-constraints");
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    let same = [
        SlotFiller::sign("head", "one"),
        SlotFiller::sign("tail", "one"),
    ];
    let result = system.derive("pair", &same, &SlotMap::identity()).unwrap();
    assert_eq!(result.surface, "a a");
    assert!(result.token.is_saturated());
    assert!(system
        .derive(
            "pair",
            &[
                SlotFiller::sign("head", "one"),
                SlotFiller::sign("tail", "many")
            ],
            &SlotMap::identity()
        )
        .is_err());
    assert!(system
        .derive(
            "pair",
            &[SlotFiller::sign("head", "one")],
            &SlotMap::identity()
        )
        .is_err());
    let reversed = source.replace("/{$slot.head} {$slot.tail}/", "/{$slot.tail} {$slot.head}/");
    let reversed = compile_system(Language::parse(&reversed).unwrap()).unwrap();
    assert!(reversed
        .derive("pair", &same, &SlotMap::identity())
        .is_err());
}

#[test]
fn documented_realization_runs_for_direct_stored_and_token_fillers() {
    let source = tagged_lang_example("realization-rules");
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    let before = system.language().dump();
    let id = system.language().sign_named("stem").unwrap().id.clone();
    for (tense, expected) in [("past", "e"), ("present", "a")] {
        let result = system
            .derive_with_context(
                "stem",
                &[SlotFiller::sign("input", "atom")],
                &SlotMap::identity(),
                DerivationContext::new().feature(Dim::Syn, "tense", tense),
            )
            .unwrap();
        assert_eq!(result.surface, expected);
        assert_eq!(result.token.construction_id, id);
        let nested = system
            .derive(
                "wrapper",
                &[SlotFiller::token("item", &result.token)],
                &SlotMap::identity(),
            )
            .unwrap();
        assert_eq!(nested.surface, expected);
    }
    assert_eq!(system.language().dump(), before);
    let lexical = source
        .replace(
            "tense = enum(present, past)",
            "tense = enum(present, past)\n            tense = past",
        )
        .replace("        slots:\n            input [*]\n", "")
        .replace("/{$slot.input}/", "/a/");
    let fixed = compile_system(Language::parse(&lexical).unwrap()).unwrap();
    let nested = fixed
        .derive(
            "wrapper",
            &[SlotFiller::sign("item", "stem")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(nested.surface, "e");
    assert_eq!(nested.occurrences[0].realization.as_deref(), Some("e"));
}

#[test]
fn documented_bundle_missing_optional_and_wildcard_policy() {
    let source = tagged_lang_example("realization-rules");
    let missing = source.replace("            tense = present | past\n", "");
    let required = compile_system(Language::parse(&missing).unwrap()).unwrap();
    let error = required
        .derive(
            "stem",
            &[SlotFiller::sign("input", "atom")],
            &SlotMap::identity(),
        )
        .unwrap_err();
    assert!(error.to_string().contains("(P75)"), "{error}");
    for (source, expected) in [
        (
            missing.replace("enum(present, past)", "enum(present, past)?"),
            "a",
        ),
        (missing.replace("[past]:", "[_]:"), "e"),
        (
            source.replace(
                "tense = enum(present, past)",
                "tense = enum(present, past)\n            tense = present | past",
            ),
            "a",
        ),
    ] {
        let system = compile_system(Language::parse(&source).unwrap()).unwrap();
        assert_eq!(
            system
                .derive(
                    "stem",
                    &[SlotFiller::sign("input", "atom")],
                    &SlotMap::identity()
                )
                .unwrap()
                .surface,
            expected
        );
    }
}

#[test]
fn documented_global_phonology_preserves_deep_source() {
    let system = with_readback("global-phonology");
    let before = system.language().dump();
    let result = readback(&system, "word");
    assert_eq!(result.surface, "ba");
    assert!(!result.phon_steps.is_empty());
    assert_eq!(system.language().dump(), before);
    assert!(before.contains("/pa/"));
}

#[test]
fn documented_senses_survive_derivation_and_incomplete_mounts_fail() {
    let system = with_readback("sense-network");
    let result = readback(&system, "book");
    assert_eq!(result.surface, "bo");
    assert_eq!(result.token.sem.roles[0].1.senses.len(), 2);
    assert_eq!(result.token.sem.roles[0].1.edges.len(), 1);
    let source = tagged_lang_example("indexed-mount");
    let system = with_readback("indexed-mount");
    assert_eq!(readback(&system, "atom").surface, "a");
    let partial = source.replace("    TutorialBlocks[1]", "");
    assert!(compile_system(Language::parse(&partial).unwrap()).is_err());
}
