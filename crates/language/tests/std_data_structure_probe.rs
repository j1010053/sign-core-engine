//! Bounded authoring probe: do existing .lang declarations need a data std?
//! No linguistic ontology, phon template, or evolution behavior is assumed.
use conlang_language::system::{
    compile_with_libraries, CaseBranchStatus, CompileSystemError, DerivationContext,
};
use conlang_language::{Dim, Language, LibrarySpec};

const SOURCE: &str = r#"trait LocalShape:
    syn:
        feature:
            variant = enum(plain, paired, grouped)?

paradigm LocalRelation:
    case [syn.variant]:
        [paired]: paired_item()
        [grouped]: grouped_item()
        base: plain_item()

sign plain_item:
    LocalShape[0]

sign paired_item:
    LocalShape[0]

sign grouped_item:
    LocalShape[0]
"#;

#[test]
fn data_only_trait_and_paradigm_execute_without_std_and_preserve_identity() {
    let language = Language::parse(SOURCE).unwrap();
    let canonical = language.dump();
    assert_eq!(Language::parse(&canonical).unwrap().dump(), canonical);
    let relation_id = language.paradigm_named("LocalRelation").unwrap().id.clone();
    let expected = language.sign_named("paired_item").unwrap().id.clone();
    let system = compile_with_libraries(language, LibrarySpec::default().without_std()).unwrap();
    let result = system
        .evaluate_paradigm(
            "LocalRelation",
            &DerivationContext::new().feature(Dim::Syn, "variant", "paired"),
        )
        .unwrap();
    assert_eq!(result.value.sign_id(), &expected);
    let trace = result
        .cases
        .iter()
        .find(|record| record.status == CaseBranchStatus::Matched)
        .unwrap()
        .paradigm
        .as_ref()
        .unwrap();
    assert_eq!(trace.paradigm_id, relation_id);
    assert_eq!(trace.member_sign_id, expected);
    assert_eq!(trace.member, "paired_item");
}

#[test]
fn stock_std_does_not_change_local_relation_selection_or_optional_fallback() {
    let language = Language::parse(SOURCE).unwrap();
    let bare =
        compile_with_libraries(language.clone(), LibrarySpec::default().without_std()).unwrap();
    let stock = compile_with_libraries(language.clone(), LibrarySpec::default()).unwrap();
    for (value, member) in [
        (Some("plain"), "plain_item"),
        (Some("paired"), "paired_item"),
        (Some("grouped"), "grouped_item"),
        (None, "plain_item"),
    ] {
        let context = match value {
            Some(value) => DerivationContext::new().feature(Dim::Syn, "variant", value),
            None => DerivationContext::new(),
        };
        let expected = &language.sign_named(member).unwrap().id;
        for system in [&bare, &stock] {
            let result = system.evaluate_paradigm("LocalRelation", &context).unwrap();
            assert_eq!(result.value.sign_id(), expected);
        }
    }
}

#[test]
fn local_schema_is_needed_but_does_not_have_to_come_from_std() {
    let missing_schema = SOURCE.replace("    LocalShape[0]\n", "");
    let error = compile_with_libraries(
        Language::parse(&missing_schema).unwrap(),
        LibrarySpec::default().without_std(),
    )
    .unwrap_err();
    let CompileSystemError::Validation(report) = error else {
        panic!("{error:?}")
    };
    assert!(report
        .diagnostics()
        .iter()
        .any(|d| d.code == "PARADIGM_MEMBER_FEATURE_MISSING"));

    let missing_member = SOURCE.replace("[paired]: paired_item()", "[paired]: absent_item()");
    let error = compile_with_libraries(
        Language::parse(&missing_member).unwrap(),
        LibrarySpec::default().without_std(),
    )
    .unwrap_err();
    let CompileSystemError::Validation(report) = error else {
        panic!("{error:?}")
    };
    assert!(report
        .diagnostics()
        .iter()
        .any(|d| d.code == "PARADIGM_UNKNOWN_MEMBER_SIGN" && d.message.contains("absent_item")));
}

#[test]
fn a_plain_relation_still_requires_an_explicit_selection_fallback() {
    let no_base = SOURCE.replace("        base: plain_item()\n", "");
    let error = Language::parse(&no_base).unwrap_err();
    assert!(error.msg.contains("base"), "{}", error.msg);
}
