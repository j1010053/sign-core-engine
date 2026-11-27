use conlang_changeset::{apply_edit, reconstruct::reconstruct, NodeUpdate, PrimitiveEdit};
use conlang_language::construction::{SlotFiller, SlotMap};
use conlang_language::{LanguageDocument, LibrarySpec, NodeKind, NodeRef, SignItem};

const SOURCE: &str = r#"Symbol a
Symbol b
Symbol c
Class vowel {a, b, c}
trait Parts:
    phon:
        parts:
            head
            tail = /b/
sign word:
    belongs Parts
    Parts
    phon:
        parts:
            head = /a/
        /{$self[head]}{$self[tail]}/
sign unrelated:
    phon:
        parts:
            head = /c/
        /{$self[head]}/
sign Outer:
    syn:
        slots:
            word [Parts]
    phon:
        /{$slot.word[head]}{$slot.word[tail]}/
"#;

fn base() -> LanguageDocument {
    LanguageDocument::import_new_root(SOURCE, "parts:edit").unwrap()
}

fn part(document: &LanguageDocument, owner: &str, name: &str) -> NodeRef {
    let items: Vec<_> = if let Some(sign) = document.language().sign_named(owner) {
        sign.items.iter().collect()
    } else {
        document
            .language()
            .traits
            .iter()
            .find(|t| t.name == owner)
            .unwrap()
            .blocks
            .iter()
            .flat_map(|block| &block.items)
            .collect()
    };
    let id = items
        .into_iter()
        .find_map(|item| match item {
            SignItem::PhonPart(part) if part.name == name => part.id.clone(),
            _ => None,
        })
        .unwrap();
    NodeRef::new(id, NodeKind::PhonPart)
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
    let (source, ids) = after.dump_pair().unwrap();
    assert_eq!(LanguageDocument::open(&source, &ids).unwrap(), *after);
    let mut replayed = before.clone();
    for edit in reconstruct(before, after).unwrap() {
        replayed = apply_edit(&replayed, edit, &LibrarySpec::default())
            .unwrap()
            .document;
    }
    assert_eq!(replayed.dump_pair().unwrap(), after.dump_pair().unwrap());
}

#[test]
fn rename_binds_interface_implementations_and_consumers_without_touching_other_owners() {
    let before = base();
    assert_eq!(before.identities().reference_semantics, Some(6));
    let head = part(&before, "Parts", "head");
    assert!(before.identities().refs.iter().any(|binding| binding.field.starts_with("phon_part.ref.")
        && matches!(&binding.target, conlang_language::identity::RefTargetV1::Local { target } if target == &head)));
    let after = update(
        &before,
        head.clone(),
        NodeUpdate::PhonPartName("stem".into()),
    );
    let source = after.source();
    assert!(source.contains("stem = /a/"));
    assert!(source.contains("{$slot.word[stem]}"));
    assert!(source.contains("{$self[stem]}"));
    assert!(source.contains("head = /c/"));
    assert!(source.contains("{$self[head]}"));
    assert_eq!(after.node(&head).unwrap().id, head.id);
    roundtrip(&before, &after);
    let system = conlang_language::compile_document(&after, &LibrarySpec::default()).unwrap();
    let result = system
        .derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(result.surface, "ab");
    let emitted = result
        .token
        .phon_material()
        .unwrap()
        .emissions
        .first()
        .unwrap();
    assert_eq!(emitted.definition_id, Some(part(&after, "word", "stem").id));
}

#[test]
fn template_updates_replay_and_affect_the_surface() {
    let before = base();
    let after = update(
        &before,
        part(&before, "word", "head"),
        NodeUpdate::PhonPartTemplate(Some("/c/".into())),
    );
    roundtrip(&before, &after);
    let system = conlang_language::compile_document(&after, &LibrarySpec::default()).unwrap();
    assert_eq!(
        system
            .derive(
                "Outer",
                &[SlotFiller::sign("word", "word")],
                &SlotMap::identity()
            )
            .unwrap()
            .surface,
        "cb"
    );
}

#[test]
fn slot_rename_rewrites_part_selectors_and_replays() {
    let before = base();
    let outer = before.node(&before.ref_for_sign("Outer").unwrap()).unwrap();
    let slot = before
        .identities()
        .nodes
        .iter()
        .find(|entry| entry.kind == NodeKind::Slot && entry.address.starts_with(&outer.address))
        .unwrap();
    let after = update(
        &before,
        NodeRef::new(slot.id.clone(), slot.kind),
        NodeUpdate::SlotName("verb".into()),
    );
    assert!(after
        .source()
        .contains("{$slot.verb[head]}{$slot.verb[tail]}"));
    roundtrip(&before, &after);
}

#[test]
fn textual_changeset_can_select_update_and_dump_a_part() {
    use conlang_changeset::{change_set_prelude, ChangeInterpreter, UnresolvedChangeSet};
    let before = base();
    let spec = LibrarySpec::default();
    let source = change_set_prelude(&before, &spec, "parts:chg").unwrap()
        + "\n    #0:\n        update sign(\"word\").phon_part[\"head\"].template = /c/\n";
    let resolved = UnresolvedChangeSet::parse(&source)
        .unwrap()
        .resolve(&before, &spec)
        .unwrap();
    let after = ChangeInterpreter::new(before.clone(), spec.clone(), "parts:chg")
        .unwrap()
        .run(&resolved)
        .unwrap()
        .document;
    let dump = resolved.dump().unwrap();
    let replay = UnresolvedChangeSet::parse(&dump)
        .unwrap()
        .resolve(&before, &spec)
        .unwrap();
    let replayed = ChangeInterpreter::new(before.clone(), spec, "parts:chg")
        .unwrap()
        .run(&replay)
        .unwrap()
        .document;
    assert_eq!(replayed.dump_pair().unwrap(), after.dump_pair().unwrap());
    assert!(after.source().contains("head = /c/"));
}

#[test]
fn rename_crosses_a_qualified_nested_interface_and_keeps_unrelated_parts() {
    // Indent the original interface and word as members; the outer consumer
    // intentionally stays outside the namespace.
    let prefix = SOURCE.split("sign unrelated:").next().unwrap();
    let prelude_end = prefix.find("trait Parts:").unwrap();
    let nested = prefix[prelude_end..]
        .lines()
        .map(|line| {
            let line = if line.starts_with("trait Parts:") || line.starts_with("sign word:") {
                format!("export {line}")
            } else {
                line.to_owned()
            };
            format!("    {line}\n")
        })
        .collect::<String>();
    let source = format!(
        "{}trait Namespace:\n{}sign unrelated:{}",
        &SOURCE[..prelude_end],
        nested,
        SOURCE.split_once("sign unrelated:").unwrap().1
    )
    .replace("word [Parts]", "word [Namespace.Parts]");
    let before = LanguageDocument::import_new_root(&source, "parts:nested").unwrap();
    let node = before
        .identities()
        .nodes
        .iter()
        .find(|entry| entry.kind == NodeKind::PhonPart)
        .unwrap();
    let after = update(
        &before,
        NodeRef::new(node.id.clone(), node.kind),
        NodeUpdate::PhonPartName("stem".into()),
    );
    assert!(after.source().contains("{$slot.word[stem]}"));
    assert!(after.source().contains("head = /c/"));
    roundtrip(&before, &after);
    let system = conlang_language::compile_document(&after, &LibrarySpec::default()).unwrap();
    assert_eq!(
        system
            .derive(
                "Outer",
                &[SlotFiller::sign("word", "Namespace.word")],
                &SlotMap::identity()
            )
            .unwrap()
            .surface,
        "ab"
    );
}

#[test]
fn a_part_rename_collision_is_atomic() {
    let before = base();
    let snapshot = before.dump_pair().unwrap();
    assert!(apply_edit(
        &before,
        PrimitiveEdit::Update {
            node: part(&before, "Parts", "head"),
            change: NodeUpdate::PhonPartName("tail".into()),
        },
        &LibrarySpec::default()
    )
    .is_err());
    assert_eq!(before.dump_pair().unwrap(), snapshot);
}

#[test]
fn rename_updates_part_reads_through_a_captured_generic_bound() {
    let source = SOURCE.to_owned()
        + r#"
trait Scope<T: Parts>:
    export sign Reader:
        syn:
            slots:
                word [T]
        phon:
            /{$slot.word[head]}/
sign Instance:
    belongs Scope<Parts>
"#;
    let before = LanguageDocument::import_new_root(&source, "parts:generic-edit").unwrap();
    let after = update(
        &before,
        part(&before, "Parts", "head"),
        NodeUpdate::PhonPartName("stem".into()),
    );
    roundtrip(&before, &after);
    let system = conlang_language::compile_document(&after, &LibrarySpec::default()).unwrap();
    assert_eq!(
        system
            .derive(
                "Instance.Reader",
                &[SlotFiller::sign("word", "word")],
                &SlotMap::identity()
            )
            .unwrap()
            .surface,
        "a"
    );
}

#[test]
fn rename_follows_exported_member_aliases_back_to_the_part_source() {
    let source = SOURCE.to_owned()
        + r#"
trait Scope<T: Parts>:
    export sign Form:
        belongs Parts
        Parts
        phon:
            parts:
                head = /c/
            /{$self[head]}{$self[tail]}/
sign Instance:
    belongs Scope<Parts>
sign AliasReader:
    syn:
        slots:
            word [Instance.Form]
    phon:
        /{$slot.word[head]}/
"#;
    let before = LanguageDocument::import_new_root(&source, "parts:alias-edit").unwrap();
    let derive = |document: &LanguageDocument| {
        conlang_language::compile_document(document, &LibrarySpec::default())
            .unwrap()
            .derive(
                "AliasReader",
                &[SlotFiller::sign("word", "Instance.Form")],
                &SlotMap::identity(),
            )
            .unwrap()
            .surface
    };
    assert_eq!(derive(&before), "c");
    let after = update(
        &before,
        part(&before, "Parts", "head"),
        NodeUpdate::PhonPartName("stem".into()),
    );
    roundtrip(&before, &after);
    assert_eq!(derive(&after), "c");
}

#[test]
fn inserting_moving_and_deleting_a_part_preserves_node_identity_and_replay() {
    use conlang_changeset::{Anchor, DetachedNode};
    let before = base();
    let subtree = conlang_language::Language::parse(
        "sign holder:\n    phon:\n        parts:\n            extra = /c/\n",
    )
    .unwrap()
    .signs[0]
        .items[0]
        .clone();
    let inserted = apply_edit(
        &before,
        PrimitiveEdit::Insert {
            parent: before.ref_for_sign("word").unwrap(),
            anchor: Anchor::End,
            subtree: DetachedNode::Item(subtree),
        },
        &LibrarySpec::default(),
    )
    .unwrap()
    .document;
    let extra = part(&inserted, "word", "extra");
    assert!(before.node(&extra).is_none());
    roundtrip(&before, &inserted);
    let moved = apply_edit(
        &inserted,
        PrimitiveEdit::Move {
            node: extra.clone(),
            new_parent: inserted.ref_for_sign("unrelated").unwrap(),
            anchor: Anchor::End,
        },
        &LibrarySpec::default(),
    )
    .unwrap()
    .document;
    assert_eq!(part(&moved, "unrelated", "extra"), extra);
    roundtrip(&inserted, &moved);
    let deleted = apply_edit(
        &moved,
        PrimitiveEdit::Delete {
            node: extra.clone(),
        },
        &LibrarySpec::default(),
    )
    .unwrap()
    .document;
    assert!(deleted.node(&extra).is_none());
    assert_eq!(deleted.source(), before.source());
    roundtrip(&moved, &deleted);
}
