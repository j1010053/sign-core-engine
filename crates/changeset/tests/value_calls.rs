use conlang_changeset::{apply_edit, reconstruct::reconstruct, NodeUpdate, PrimitiveEdit};
use conlang_language::{AddressSegment, LanguageDocument, LibrarySpec, NodeKind, NodeRef};

const SOURCE: &str = r#"Symbol a
Symbol e
sign word:
    phon:
        /a/
sign other:
    phon:
        /e/
sign Wrap:
    syn:
        slots:
            stem [*]
    phon:
        /{$slot.stem}/
sign OtherWrap:
    syn:
        slots:
            stem [*]
    phon:
        /e{$slot.stem}/
sign Apply:
    syn:
        slots:
            form [Wrap]
            value [*]
    phon:
        /a/
    case:
        base: $slot.form(stem: {$slot.value})
sign entry:
    case:
        base: Wrap()(stem: word())
sign auto:
    syn:
        slots:
            result [Wrap]
        map result autofill Wrap()(stem: word())
    phon:
        /{$slot.result}/
"#;

fn base() -> LanguageDocument {
    LanguageDocument::import_new_root(SOURCE, "evo:value-call").unwrap()
}

fn update(before: &LanguageDocument, node: NodeRef, change: NodeUpdate) -> LanguageDocument {
    apply_edit(
        before,
        PrimitiveEdit::Update { node, change },
        &LibrarySpec::default(),
    )
    .unwrap()
    .document
}

fn roundtrip(before: &LanguageDocument, after: &LanguageDocument) {
    let (source, sidecar) = after.dump_pair().unwrap();
    assert_eq!(&LanguageDocument::open(&source, &sidecar).unwrap(), after);
    let edits = reconstruct(before, after).unwrap();
    assert!(!edits.is_empty());
    let mut replayed = before.clone();
    for edit in edits {
        replayed = apply_edit(&replayed, edit, &LibrarySpec::default())
            .unwrap()
            .document;
    }
    assert_eq!(replayed.source(), after.source());
    assert_eq!(replayed.identities(), after.identities());
}

#[test]
fn value_call_targets_have_independent_identity_and_roundtrip_updates() {
    let before = base();
    assert_eq!(before.identities().reference_semantics, Some(5));
    let child = before
        .identities()
        .nodes
        .iter()
        .find(|n| n.address.0.last() == Some(&AddressSegment::ApplicationCallee))
        .unwrap();
    let reference = NodeRef::new(child.id.clone(), NodeKind::Application);
    let replacement =
        conlang_language::parser::parse_sign_application_source("OtherWrap()").unwrap();
    let after = update(
        &before,
        reference.clone(),
        NodeUpdate::SignApplication(replacement),
    );
    assert_eq!(
        after.resolve_node(&reference).unwrap().node.id,
        reference.id
    );
    roundtrip(&before, &after);
    let system = conlang_language::compile_system_ref(after.language()).unwrap();
    let value = system
        .evaluate_sign_expression("entry", &conlang_language::DerivationContext::new())
        .unwrap()
        .value;
    assert_eq!(value.token().unwrap().phon_form().unwrap(), "ea");
}

#[test]
fn rename_reaches_chained_targets_arguments_and_autofill_targets() {
    let before = base();
    let after = update(
        &before,
        before.ref_for_sign("Wrap").unwrap(),
        NodeUpdate::Rename("Wrapper".to_owned()),
    );
    assert!(after.source().contains("Wrapper()(stem: word())"));
    assert!(!after.source().contains("Wrap()"));
    roundtrip(&before, &after);
}

#[test]
fn local_slot_rename_updates_value_callees_and_preserves_unrelated_parameters() {
    let before = base();
    let owner = before.ref_for_sign("Apply").unwrap();
    let slot = before
        .identities()
        .nodes
        .iter()
        .find(|n| n.parent.as_ref() == Some(&owner.id) && n.kind == NodeKind::Slot)
        .unwrap();
    let after = update(
        &before,
        NodeRef::new(slot.id.clone(), slot.kind),
        NodeUpdate::SlotName("operator".to_owned()),
    );
    assert!(after
        .source()
        .contains("$slot.operator(stem: {$slot.value})"));
    assert!(after.source().contains("Wrap()(stem: word())"));
    roundtrip(&before, &after);
}

#[test]
fn static_returned_value_parameter_rename_reaches_outer_continuations() {
    let before = base();
    let owner = before.ref_for_sign("Wrap").unwrap();
    let slot = before
        .identities()
        .nodes
        .iter()
        .find(|n| n.parent.as_ref() == Some(&owner.id) && n.kind == NodeKind::Slot)
        .unwrap();
    let after = update(
        &before,
        NodeRef::new(slot.id.clone(), slot.kind),
        NodeUpdate::SlotName("root".to_owned()),
    );
    assert!(after.source().contains("Wrap()(root: word())"));
    assert!(after.source().contains("$slot.form(root: {$slot.value})"));
    roundtrip(&before, &after);
}

#[test]
fn a_value_call_sidecar_cannot_claim_legacy_reference_semantics() {
    let before = base();
    let (source, _) = before.dump_pair().unwrap();
    let manifest = before
        .manifest_json()
        .unwrap()
        .replace("\"reference_semantics\": 5", "\"reference_semantics\": 4");
    let error = LanguageDocument::open(&source, &manifest).unwrap_err();
    assert!(error.to_string().contains("reference_semantics 5"));
}

#[test]
fn factory_and_returned_value_parameter_names_are_not_confused() {
    let source = format!("{SOURCE}\nsign Factory:\n    syn:\n        slots:\n            stem [*]?\n    phon:\n        /a/\n    case:\n        base: OtherWrap()\nsign factory_entry:\n    case:\n        base: Factory()(stem: word())\n");
    let before = LanguageDocument::import_new_root(&source, "evo:factory-call").unwrap();
    for (owner, expected) in [
        ("Factory", "Factory()(stem: word())"),
        ("OtherWrap", "Factory()(root: word())"),
    ] {
        let owner = before.ref_for_sign(owner).unwrap();
        let slot = before
            .identities()
            .nodes
            .iter()
            .find(|n| n.parent.as_ref() == Some(&owner.id) && n.kind == NodeKind::Slot)
            .unwrap();
        let after = update(
            &before,
            NodeRef::new(slot.id.clone(), slot.kind),
            NodeUpdate::SlotName("root".to_owned()),
        );
        assert!(after.source().contains(expected), "{}", after.source());
        roundtrip(&before, &after);
        let system = conlang_language::compile_system_ref(after.language()).unwrap();
        let result = system
            .evaluate_sign_expression("factory_entry", &conlang_language::DerivationContext::new())
            .unwrap();
        assert_eq!(result.value.token().unwrap().phon_form().unwrap(), "ea");
    }
}
