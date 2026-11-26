//! Characterization probes for the 2026-09-12 authoring review.
//! These document current limitations, not approval of their final semantics.
//! Runtime probes use the complete derive entry point, including phonology.
use conlang_language::construction::{SlotFiller, SlotMap};
use conlang_language::system::compile_system;
use conlang_language::Language;

const INVENTORY: &str = "Symbol a\nSymbol e\nClass vowel {a, e}\n";

#[test]
fn nullary_stored_sign_projection_reaches_phon_after_i37() {
    let source = format!(
        "{INVENTORY}\nsign atom:\n    phon:\n        /a/\n\nsign outer:\n    syn:\n        slots:\n            item [*]\n    phon:\n        /{{$slot.item}}/\n        realization:\n            case:\n                base:\n                    /{{atom().phon.ret}}/\n"
    );
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    let result = system
        .derive(
            "outer",
            &[SlotFiller::sign("item", "atom")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(result.surface, "a");
}

#[test]
fn stored_filler_runs_the_same_rules_as_direct_derive() {
    let source = format!(
        "{INVENTORY}\nmarker trait AuditChanged:\n\nsign atom:\n    belongs AuditChanged\n    syn:\n        slots:\n            unused [*]?\n    phon:\n        /a/\n        realization:\n            case:\n                $self == [AuditChanged]:\n                    a => e\n\nsign outer:\n    syn:\n        slots:\n            item [*]\n    phon:\n        /{{$slot.item}}/\n"
    );
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    let direct = system.derive("atom", &[], &SlotMap::identity()).unwrap();
    assert_eq!(direct.surface, "e");
    let nested = system
        .derive(
            "outer",
            &[SlotFiller::sign("item", "atom")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(nested.surface, direct.surface);
    assert_eq!(nested.occurrences[0].realization.as_deref(), Some("e"));
    assert_eq!(
        nested.occurrences[0].cases.last().unwrap().target,
        "phon.realization"
    );
    assert_eq!(
        nested.occurrences[0].source,
        conlang_language::construction::FillerProvenance::StoredSign("atom".into())
    );
}

#[test]
fn bundle_and_guard_both_reject_missing_required_values() {
    let body = "sign chooser:\n    syn:\n        slots:\n            unused [*]?\n        feature:\n            number = enum(sg, pl)\n    phon:\n        /a/\n        realization:\n            case [syn.number]:\n                [sg]:\n                    /e/\n                base:\n";
    let source = format!("{INVENTORY}\n{body}");
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    let error = system
        .derive("chooser", &[], &SlotMap::identity())
        .unwrap_err();
    assert!(error.to_string().contains("(P75)"), "{error}");
    let guarded = source
        .replace("case [syn.number]:", "case:")
        .replace("[sg]:", "$self.syn.number == sg:");
    let system = compile_system(Language::parse(&guarded).unwrap()).unwrap();
    assert!(system.derive("chooser", &[], &SlotMap::identity()).is_err());
}

#[test]
fn indexed_trait_mount_requires_all_blocks_not_just_the_selected_one() {
    let source = "trait AuditBlocks:\n    phon:\n        /a/\n    ==\n    phon:\n        /e/\n\nsign atom:\n    belongs AuditBlocks\n    AuditBlocks[0]\n";
    let language = Language::parse(source).unwrap();
    assert!(compile_system(language).is_err());
    let complete = source.replace(
        "    AuditBlocks[0]",
        "    AuditBlocks[0]\n    AuditBlocks[1]",
    );
    compile_system(Language::parse(&complete).unwrap()).unwrap();
}
