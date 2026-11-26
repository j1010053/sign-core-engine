use conlang_changeset::{apply_edit, reconstruct::reconstruct, NodeUpdate, PrimitiveEdit};
use conlang_language::{LanguageDocument, LibrarySpec, NodeKind, NodeRef, SignItem};
use conlang_language::construction::{SlotFiller, SlotMap};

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
        document.language().traits.iter().find(|t| t.name == owner).unwrap()
            .blocks.iter().flat_map(|block| &block.items).collect()
    };
    let id = items.into_iter().find_map(|item| match item {
        SignItem::PhonPart(part) if part.name == name => part.id.clone(), _ => None,
    }).unwrap();
    NodeRef::new(id, NodeKind::PhonPart)
}

fn update(before: &LanguageDocument, node: NodeRef, change: NodeUpdate) -> LanguageDocument {
    apply_edit(before, PrimitiveEdit::Update { node, change }, &LibrarySpec::default()).unwrap().document
}

fn roundtrip(before: &LanguageDocument, after: &LanguageDocument) {
    let (source, ids) = after.dump_pair().unwrap();
    assert_eq!(LanguageDocument::open(&source, &ids).unwrap(), *after);
    let mut replayed = before.clone();
    for edit in reconstruct(before, after).unwrap() {
        replayed = apply_edit(&replayed, edit, &LibrarySpec::default()).unwrap().document;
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
    let after = update(&before, head.clone(), NodeUpdate::PhonPartName("stem".into()));
    let source = after.source();
    assert!(source.contains("stem = /a/"));
    assert!(source.contains("{$slot.word[stem]}"));
    assert!(source.contains("{$self[stem]}"));
    assert!(source.contains("head = /c/"));
    assert!(source.contains("{$self[head]}"));
    assert_eq!(after.node(&head).unwrap().id, head.id);
    roundtrip(&before, &after);
    let system = conlang_language::compile_document(&after, &LibrarySpec::default()).unwrap();
    let result = system.derive("Outer", &[SlotFiller::sign("word", "word")], &SlotMap::identity()).unwrap();
    assert_eq!(result.surface, "ab");
    let emitted = result.token.phon_material().unwrap().emissions.first().unwrap();
    assert_eq!(emitted.definition_id, Some(part(&after, "word", "stem").id));
}

#[test]
fn template_updates_replay_and_affect_the_surface() {
    let before = base();
    let after = update(&before, part(&before, "word", "head"), NodeUpdate::PhonPartTemplate(Some("/c/".into())));
    roundtrip(&before, &after);
    let system = conlang_language::compile_document(&after, &LibrarySpec::default()).unwrap();
    assert_eq!(system.derive("Outer", &[SlotFiller::sign("word", "word")], &SlotMap::identity()).unwrap().surface, "cb");
}

#[test]
fn slot_rename_rewrites_part_selectors_and_replays() {
    let before = base();
    let outer = before.node(&before.ref_for_sign("Outer").unwrap()).unwrap();
    let slot = before.identities().nodes.iter().find(|entry| entry.kind == NodeKind::Slot && entry.address.starts_with(&outer.address)).unwrap();
    let after = update(&before, NodeRef::new(slot.id.clone(), slot.kind), NodeUpdate::SlotName("verb".into()));
    assert!(after.source().contains("{$slot.verb[head]}{$slot.verb[tail]}"));
    roundtrip(&before, &after);
}

#[test]
fn textual_changeset_can_select_update_and_dump_a_part() {
    use conlang_changeset::{change_set_prelude, ChangeInterpreter, UnresolvedChangeSet};
    let before = base();
    let spec = LibrarySpec::default();
    let source = change_set_prelude(&before, &spec, "parts:chg").unwrap()
        + "\n    #0:\n        update sign(\"word\").phon_part[\"head\"].template = /c/\n";
    let resolved = UnresolvedChangeSet::parse(&source).unwrap().resolve(&before, &spec).unwrap();
    let after = ChangeInterpreter::new(before.clone(), spec.clone(), "parts:chg").unwrap().run(&resolved).unwrap().document;
    let dump = resolved.dump().unwrap();
    let replay = UnresolvedChangeSet::parse(&dump).unwrap().resolve(&before, &spec).unwrap();
    let replayed = ChangeInterpreter::new(before.clone(), spec, "parts:chg").unwrap().run(&replay).unwrap().document;
    assert_eq!(replayed.dump_pair().unwrap(), after.dump_pair().unwrap());
    assert!(after.source().contains("head = /c/"));
}
