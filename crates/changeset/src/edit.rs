//! Transactional primitive edit entry points.
//! Debug: set `CONLANG_LOG=changeset::edit=debug` in the host.

use crate::edit::access::field_mismatch;
use crate::edit::access::{
    address_list_position, application_at, application_at_mut, case_at, case_at_mut,
    case_branch_at, case_branch_at_mut, definition_at_mut, is_item_kind, item_at_address,
    item_at_address_mut, item_group, items_at, items_at_mut, kind_at, members_at, members_at_mut,
    parse_belongs_target, phon_container_block, phon_container_block_mut, phon_element_raw_mut,
    phon_statement_at_mut, push_phon_children, reject_flat_field_on_phon_block,
    reject_stage_statement, rule_at, rule_at_mut, segment, segment_index, set_rule_branch,
    sign_at_mut, slot_at_mut, trait_at, trait_at_mut, ListKey,
};
use crate::edit::model::{
    expression_node_kind, item_kind, Anchor, DetachedNode, EditError, EditOutcome, LanguageDiff,
    LanguageDiffEntry, NodeUpdate, PrimitiveEdit, PrimitiveKind, PrimitiveRecord, RecordDiagnostic,
};
use crate::edit::references::{rewrite_sign_refs, rewrite_slot_consumers, slot_rename_scope};
use crate::edit::snapshot::{
    edit_anchor, edit_parent, edit_target, primitive_kind, snapshot_by_id, snapshot_for,
};
use conlang_language::{
    check_document, check_document_with_packages, AddressSegment, Diagnostic, Dim, Expression,
    IdentityError, IdentityManifestV2, Language, LanguageDocument, LibrarySpec, NodeAddress,
    NodeEntryV1, NodeId, NodeKind, NodeRef, PhonBlock, ResolvedPackages, Severity,
    SignArgumentValue, SignItem, SlotMapOp, ValidationReport,
};
use std::collections::{BTreeMap, BTreeSet};

pub fn apply_edit(
    source: &LanguageDocument,
    edit: PrimitiveEdit,
    libraries: &LibrarySpec,
) -> Result<EditOutcome, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "apply_edit");
    apply_edit_impl(source, edit, |candidate| {
        check_document(candidate, libraries)
    })
}

/// Apply one primitive edit against an already-resolved package snapshot.
/// No embedded catalog lookup occurs during validation.
pub fn apply_edit_with_packages(
    source: &LanguageDocument,
    edit: PrimitiveEdit,
    packages: &ResolvedPackages,
) -> Result<EditOutcome, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "apply_edit_with_packages");
    apply_edit_impl(source, edit, |candidate| {
        check_document_with_packages(candidate, packages)
    })
}

pub(crate) fn apply_edit_impl(
    source: &LanguageDocument,
    edit: PrimitiveEdit,
    validate: impl FnOnce(&LanguageDocument) -> ValidationReport,
) -> Result<EditOutcome, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "apply_edit_impl");
    let before = source.clone();
    let operation = primitive_kind(&edit);
    let target = edit_target(&edit);
    let parent = edit_parent(&edit);
    let anchor = edit_anchor(&edit);
    let before_snapshot = target
        .as_ref()
        .and_then(|reference| snapshot_for(source, reference));

    let candidate = apply_structural(source.clone(), &edit)?;
    let validation = validate(&candidate);
    if validation.has_errors() {
        return Err(EditError::Validation(Box::new(validation)));
    }
    let diff = LanguageDiff::between(&before, &candidate);
    let mut allocated_ids = Vec::new();
    let mut deleted_ids = Vec::new();
    let mut moved_ids = Vec::new();
    for entry in &diff.entries {
        match entry {
            LanguageDiffEntry::Inserted(node) => allocated_ids.push(node.id.clone()),
            LanguageDiffEntry::Deleted(node) => deleted_ids.push(node.id.clone()),
            LanguageDiffEntry::Moved { after, .. } => moved_ids.push(after.id.clone()),
            LanguageDiffEntry::Updated { .. } => {}
        }
    }
    let after_snapshot = match operation {
        PrimitiveKind::Insert => allocated_ids
            .first()
            .and_then(|id| snapshot_by_id(&candidate, id)),
        PrimitiveKind::Delete => None,
        PrimitiveKind::Update | PrimitiveKind::Move => target
            .as_ref()
            .and_then(|reference| snapshot_for(&candidate, reference)),
    };
    let diagnostics = validation
        .diagnostics()
        .iter()
        .map(|diagnostic| RecordDiagnostic {
            severity: diagnostic.severity,
            code: diagnostic.code.to_owned(),
            message: diagnostic.message.clone(),
        })
        .collect();
    Ok(EditOutcome {
        document: candidate,
        record: PrimitiveRecord {
            operation,
            target,
            parent,
            anchor,
            before: before_snapshot,
            after: after_snapshot,
            allocated_ids,
            deleted_ids,
            moved_ids,
            diagnostics,
            diff,
        },
    })
}

pub(crate) fn apply_structural(
    source: LanguageDocument,
    edit: &PrimitiveEdit,
) -> Result<LanguageDocument, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "apply_structural");
    match edit {
        PrimitiveEdit::Insert {
            parent,
            anchor,
            subtree,
        } => insert(source, parent, anchor, subtree.clone()),
        PrimitiveEdit::Delete { node } => delete(source, node),
        PrimitiveEdit::Update { node, change } => update(source, node, change.clone()),
        PrimitiveEdit::Move {
            node,
            new_parent,
            anchor,
        } => move_node(source, node, new_parent, anchor),
    }
}

pub(crate) fn ensure_target<'a>(
    source: &'a LanguageDocument,
    reference: &NodeRef,
) -> Result<&'a NodeEntryV1, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "ensure_target");
    if !source.owns(&reference.id) {
        return Err(EditError::ExternalTarget(reference.id.clone()));
    }
    let entry = source
        .node(reference)
        .ok_or_else(|| EditError::TargetNotFound(reference.clone()))?;
    Ok(entry)
}

pub(crate) fn shift_list(
    manifest: &mut IdentityManifestV2,
    parent: &NodeAddress,
    key: ListKey,
    from: usize,
    delta: isize,
) {
    for entry in &mut manifest.nodes {
        if !entry.address.starts_with(parent) || entry.address.0.len() <= parent.0.len() {
            continue;
        }
        let position = parent.0.len();
        let Some(index) = segment_index(&entry.address.0[position], key) else {
            continue;
        };
        if index >= from {
            entry.address.0[position] = segment(key, index.saturating_add_signed(delta));
        }
    }
}

pub(crate) fn extract_identity_subtree(
    manifest: &mut IdentityManifestV2,
    prefix: &NodeAddress,
) -> Vec<NodeEntryV1> {
    conlang_observability::trace_entry!("changeset::edit", "extract_identity_subtree");
    let mut extracted = Vec::new();
    manifest.nodes.retain(|entry| {
        if entry.address.starts_with(prefix) {
            extracted.push(entry.clone());
            false
        } else {
            true
        }
    });
    extracted
}

pub(crate) fn attach_identity_subtree(
    manifest: &mut IdentityManifestV2,
    mut subtree: Vec<NodeEntryV1>,
    old_prefix: &NodeAddress,
    new_prefix: &NodeAddress,
    new_parent: &NodeId,
) {
    conlang_observability::trace_entry!("changeset::edit", "attach_identity_subtree");
    let root_id = subtree
        .iter()
        .find(|entry| &entry.address == old_prefix)
        .map(|entry| entry.id.clone());
    for entry in &mut subtree {
        if entry.address.starts_with(old_prefix) {
            let suffix = entry.address.0[old_prefix.0.len()..].to_vec();
            entry.address.0 = new_prefix.0.clone();
            entry.address.0.extend(suffix);
        }
        if root_id.as_ref() == Some(&entry.id) {
            entry.parent = Some(new_parent.clone());
        }
    }
    manifest.nodes.extend(subtree);
}

pub(crate) fn allocate_id(manifest: &mut IdentityManifestV2) -> Result<NodeId, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "allocate_id");
    let allocator = manifest
        .allocators
        .iter_mut()
        .find(|allocator| allocator.namespace == manifest.active_namespace)
        .ok_or_else(|| {
            EditError::Identity(IdentityError::InvalidManifest(
                "active namespace has no allocator".to_owned(),
            ))
        })?;
    let ordinal = allocator.next_ordinal;
    allocator.next_ordinal = allocator
        .next_ordinal
        .checked_add(1)
        .ok_or(EditError::IdExhausted)?;
    Ok(NodeId::new(
        conlang_language::IdentityNamespace::Document(allocator.namespace.clone()),
        ordinal,
    ))
}

pub(crate) fn finish_edit(
    language: Language,
    manifest: IdentityManifestV2,
) -> Result<LanguageDocument, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "finish_edit");
    // The source tree is authoritative after an edit. Reparse its canonical
    // spelling so source locations move with their nodes; otherwise a moved
    // branch would dump/reopen with different line provenance despite having
    // the same stable identity manifest.
    let canonical = language.dump();
    let language = Language::parse(&canonical)
        .map_err(|error| EditError::Identity(IdentityError::Parse(error.to_string())))?;
    LanguageDocument::from_edit_parts(language, manifest).map_err(EditError::from)
}

pub(crate) fn insert(
    source: LanguageDocument,
    parent_ref: &NodeRef,
    anchor: &Anchor,
    subtree: DetachedNode,
) -> Result<LanguageDocument, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "insert");
    let parent = ensure_target(&source, parent_ref)?.clone();
    let (mut language, mut manifest) = source.into_edit_parts();
    let (key, index, address) = insertion_site(&language, &manifest, &parent, anchor, &subtree)?;
    shift_list(&mut manifest, &parent.address, key, index, 1);
    insert_payload(&mut language, &parent, index, subtree)?;
    allocate_inserted_subtree(&language, &mut manifest, &address, Some(parent.id.clone()))?;
    finish_edit(language, manifest)
}

pub(crate) fn insertion_site(
    language: &Language,
    manifest: &IdentityManifestV2,
    parent: &NodeEntryV1,
    anchor: &Anchor,
    subtree: &DetachedNode,
) -> Result<(ListKey, usize, NodeAddress), EditError> {
    conlang_observability::trace_entry!("changeset::edit", "insertion_site");
    let child = subtree.kind();
    let (key, length, group) = match (parent.kind, child) {
        (NodeKind::Language, NodeKind::DslDeclaration) => {
            (ListKey::Dsl, language.dsl_decls.len(), None)
        }
        (NodeKind::Language, NodeKind::Distribution) => {
            (ListKey::Distribution, language.distribution.len(), None)
        }
        (NodeKind::Language, NodeKind::Trait) => (ListKey::Traits, language.traits.len(), None),
        (NodeKind::Language, NodeKind::Paradigm) => {
            (ListKey::Paradigms, language.paradigms.len(), None)
        }
        (NodeKind::Language, NodeKind::Sign) => (ListKey::Signs, language.signs.len(), None),
        (NodeKind::Trait | NodeKind::Sign, NodeKind::Trait) => (
            ListKey::Traits,
            members_at(language, &parent.address)?.traits.len(),
            None,
        ),
        (NodeKind::Trait | NodeKind::Sign, NodeKind::Sign) => (
            ListKey::Signs,
            members_at(language, &parent.address)?.signs.len(),
            None,
        ),
        (NodeKind::Trait | NodeKind::Sign, NodeKind::Paradigm) => (
            ListKey::Paradigms,
            members_at(language, &parent.address)?.paradigms.len(),
            None,
        ),
        (NodeKind::Trait, NodeKind::Block) => {
            let trait_def = trait_at(language, &parent.address)?;
            (ListKey::Blocks, trait_def.blocks.len(), None)
        }
        (NodeKind::Sign | NodeKind::Block | NodeKind::CaseBranch, kind) if is_item_kind(kind) => {
            let items = items_at(language, parent)?;
            (
                ListKey::Items,
                items.len(),
                match subtree {
                    DetachedNode::Item(item) => Some(item_group(item)),
                    _ => None,
                },
            )
        }
        (NodeKind::Rule | NodeKind::FeatureRule, NodeKind::RuleElseBranch) => {
            let rule = rule_at(language, &parent.address)?;
            reject_flat_field_on_phon_block(rule, "else")?;
            (ListKey::RuleElse, rule.else_chain.len(), None)
        }
        (NodeKind::Rule | NodeKind::FeatureRule, NodeKind::RuleThenBranch) => {
            let rule = rule_at(language, &parent.address)?;
            reject_flat_field_on_phon_block(rule, "then")?;
            (ListKey::RuleThen, rule.then_chain.len(), None)
        }
        (NodeKind::Case, NodeKind::CaseBranch) => {
            let case = case_at(language, &parent.address).ok_or_else(|| {
                EditError::FieldMismatch("case parent address is stale".to_owned())
            })?;
            (ListKey::CaseBranches, case.branches.len(), None)
        }
        // P46 S3: insert a statement into a phon `Leaf`, or a sub-block into a
        // phon `Then`/`Else`. Parent is a rule (its phon_block root) or a nested
        // `PhonBlockNode`.
        (
            NodeKind::Rule | NodeKind::FeatureRule | NodeKind::PhonBlockNode,
            NodeKind::PhonStatement,
        ) => match phon_container_block(language, &parent.address)? {
            PhonBlock::Leaf(statements) => (ListKey::PhonLeaf, statements.len(), None),
            _ => {
                return Err(EditError::ParentKind {
                    child,
                    parent: parent.kind,
                })
            }
        },
        (
            NodeKind::Rule | NodeKind::FeatureRule | NodeKind::PhonBlockNode,
            NodeKind::PhonBlockNode,
        ) => match phon_container_block(language, &parent.address)? {
            PhonBlock::Then(elements) => (ListKey::PhonThen, elements.len(), None),
            PhonBlock::Else(elements) => (ListKey::PhonElse, elements.len(), None),
            _ => {
                return Err(EditError::ParentKind {
                    child,
                    parent: parent.kind,
                })
            }
        },
        _ => {
            return Err(EditError::ParentKind {
                child,
                parent: parent.kind,
            })
        }
    };
    if matches!(
        key,
        ListKey::Traits | ListKey::Paradigms | ListKey::Signs | ListKey::Distribution
    ) {
        if !matches!(anchor, Anchor::End) {
            return Err(EditError::AnchorInvalid(
                "canonical unordered collections accept only End".to_owned(),
            ));
        }
        let index = canonical_unordered_index(
            if matches!(parent.kind, NodeKind::Trait | NodeKind::Sign) {
                members_at(language, &parent.address)?
            } else {
                language
            },
            key,
            subtree,
        );
        return Ok((key, index, parent.address.child(segment(key, index))));
    }
    let index = anchor_index(language, manifest, parent, key, length, group, anchor)?;
    Ok((key, index, parent.address.child(segment(key, index))))
}

pub(crate) fn canonical_unordered_index(
    language: &Language,
    key: ListKey,
    subtree: &DetachedNode,
) -> usize {
    match (key, subtree) {
        (ListKey::Traits, DetachedNode::Trait(value)) => language
            .traits
            .iter()
            .position(|item| (!item.global, &item.name) > (!value.global, &value.name))
            .unwrap_or(language.traits.len()),
        (ListKey::Signs, DetachedNode::Sign(value)) => language
            .signs
            .iter()
            .position(|item| item.name > value.name)
            .unwrap_or(language.signs.len()),
        (ListKey::Paradigms, DetachedNode::Paradigm(value)) => language
            .paradigms
            .iter()
            .position(|item| item.name > value.name)
            .unwrap_or(language.paradigms.len()),
        (ListKey::Distribution, DetachedNode::Distribution { key, value }) => language
            .distribution
            .iter()
            .position(|item| item > &(key.clone(), value.clone()))
            .unwrap_or(language.distribution.len()),
        _ => 0,
    }
}

pub(crate) fn anchor_index(
    language: &Language,
    manifest: &IdentityManifestV2,
    parent: &NodeEntryV1,
    key: ListKey,
    length: usize,
    group: Option<u16>,
    anchor: &Anchor,
) -> Result<usize, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "anchor_index");
    let group_bounds = || -> Result<(usize, usize), EditError> {
        if key != ListKey::Items {
            return Ok((0, length));
        }
        let items = items_at(language, parent)?;
        let group =
            group.ok_or_else(|| EditError::AnchorInvalid("missing item group".to_owned()))?;
        let start = items
            .iter()
            .position(|item| item_group(item) >= group)
            .unwrap_or(items.len());
        let end = items
            .iter()
            .position(|item| item_group(item) > group)
            .unwrap_or(items.len());
        Ok((start, end))
    };
    match anchor {
        Anchor::Start => Ok(group_bounds()?.0),
        Anchor::End => Ok(group_bounds()?.1),
        Anchor::Before(reference) | Anchor::After(reference) => {
            let anchor_entry = manifest
                .nodes
                .iter()
                .find(|entry| entry.id == reference.id && entry.kind == reference.expected)
                .ok_or_else(|| EditError::TargetNotFound(reference.clone()))?;
            if anchor_entry.parent.as_ref() != Some(&parent.id) {
                return Err(EditError::AnchorInvalid(
                    "Before/After anchor belongs to another parent".to_owned(),
                ));
            }
            let position = parent.address.0.len();
            let index = anchor_entry
                .address
                .0
                .get(position)
                .and_then(|segment| segment_index(segment, key))
                .ok_or_else(|| {
                    EditError::AnchorInvalid("anchor is in another logical sequence".to_owned())
                })?;
            if let Some(group) = group {
                let anchor_item = items_at(language, parent)?
                    .get(index)
                    .ok_or_else(|| EditError::AnchorInvalid("anchor index is stale".to_owned()))?;
                if item_group(anchor_item) != group {
                    return Err(EditError::AnchorInvalid(
                        "anchor is in another canonical item group".to_owned(),
                    ));
                }
            }
            Ok(index + usize::from(matches!(anchor, Anchor::After(_))))
        }
    }
}

pub(crate) fn insert_payload(
    language: &mut Language,
    parent: &NodeEntryV1,
    index: usize,
    subtree: DetachedNode,
) -> Result<(), EditError> {
    if matches!(parent.kind, NodeKind::Trait | NodeKind::Sign)
        && matches!(
            subtree,
            DetachedNode::Trait(_) | DetachedNode::Sign(_) | DetachedNode::Paradigm(_)
        )
    {
        let mut local_parent = parent.clone();
        local_parent.kind = NodeKind::Language;
        local_parent.address = NodeAddress::root();
        return insert_payload(
            members_at_mut(language, &parent.address)?,
            &local_parent,
            index,
            subtree,
        );
    }

    conlang_observability::trace_entry!("changeset::edit", "insert_payload");
    match subtree {
        DetachedNode::DslDeclaration(value) if parent.kind == NodeKind::Language => {
            language.dsl_decls.insert(index, value)
        }
        DetachedNode::Distribution { key, value } if parent.kind == NodeKind::Language => {
            language.distribution.insert(index, (key, value))
        }
        DetachedNode::Trait(value) if parent.kind == NodeKind::Language => {
            language.traits.insert(index, value)
        }
        DetachedNode::Paradigm(mut value) if parent.kind == NodeKind::Language => {
            value.id = language.fresh_paradigm_id();
            language.paradigms.insert(index, value)
        }
        DetachedNode::Sign(mut value) if parent.kind == NodeKind::Language => {
            value.id = language.fresh_sign_id();
            reassign_rule_ids(language, &mut value.items);
            language.signs.insert(index, value)
        }
        DetachedNode::Block(value) if parent.kind == NodeKind::Trait => {
            trait_at_mut(language, &parent.address)?
                .blocks
                .insert(index, value)
        }
        DetachedNode::Item(mut value)
            if matches!(
                parent.kind,
                NodeKind::Sign | NodeKind::Block | NodeKind::CaseBranch
            ) =>
        {
            reassign_item_rule_id(language, &mut value);
            items_at_mut(language, parent)?.insert(index, value)
        }
        DetachedNode::RuleElseBranch(value)
            if matches!(parent.kind, NodeKind::Rule | NodeKind::FeatureRule) =>
        {
            rule_at_mut(language, &parent.address)?
                .else_chain
                .insert(index, value)
        }
        DetachedNode::RuleThenBranch(value)
            if matches!(parent.kind, NodeKind::Rule | NodeKind::FeatureRule) =>
        {
            rule_at_mut(language, &parent.address)?
                .then_chain
                .insert(index, value)
        }
        DetachedNode::PhonStatement(value)
            if matches!(
                parent.kind,
                NodeKind::Rule | NodeKind::FeatureRule | NodeKind::PhonBlockNode
            ) =>
        {
            reject_stage_statement(&value)?;
            match phon_container_block_mut(language, &parent.address)? {
                PhonBlock::Leaf(statements) => statements.insert(index, value),
                _ => {
                    return Err(EditError::ParentKind {
                        child: NodeKind::PhonStatement,
                        parent: parent.kind,
                    })
                }
            }
        }
        DetachedNode::PhonBlockNode(value)
            if matches!(
                parent.kind,
                NodeKind::Rule | NodeKind::FeatureRule | NodeKind::PhonBlockNode
            ) =>
        {
            match phon_container_block_mut(language, &parent.address)? {
                PhonBlock::Then(elements) | PhonBlock::Else(elements) => {
                    elements.insert(index, value)
                }
                _ => {
                    return Err(EditError::ParentKind {
                        child: NodeKind::PhonBlockNode,
                        parent: parent.kind,
                    })
                }
            }
        }
        DetachedNode::CaseBranch(value) if parent.kind == NodeKind::Case => {
            case_at_mut(language, &parent.address)?
                .branches
                .insert(index, value)
        }
        other => {
            return Err(EditError::ParentKind {
                child: other.kind(),
                parent: parent.kind,
            })
        }
    }
    Ok(())
}

pub(crate) fn reassign_rule_ids(language: &mut Language, items: &mut [SignItem]) {
    for item in items {
        reassign_item_rule_id(language, item);
    }
}

pub(crate) fn reassign_item_rule_id(language: &mut Language, item: &mut SignItem) {
    if let SignItem::Rule(rule) | SignItem::FeatureRule(rule) = item {
        rule.id = language.fresh_rule_id();
    }
}

pub(crate) fn allocate_inserted_subtree(
    language: &Language,
    manifest: &mut IdentityManifestV2,
    address: &NodeAddress,
    parent: Option<NodeId>,
) -> Result<NodeId, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "allocate_inserted_subtree");
    let kind = kind_at(language, address).ok_or_else(|| {
        EditError::FieldMismatch(format!("inserted node at {address:?} is not addressable"))
    })?;
    let id = allocate_id(manifest)?;
    manifest.nodes.push(NodeEntryV1 {
        id: id.clone(),
        kind,
        parent,
        address: address.clone(),
    });
    for child in child_addresses(language, address, kind)? {
        allocate_inserted_subtree(language, manifest, &child, Some(id.clone()))?;
    }
    Ok(id)
}

pub(crate) fn child_addresses(
    language: &Language,
    address: &NodeAddress,
    kind: NodeKind,
) -> Result<Vec<NodeAddress>, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "child_addresses");
    let mut children = Vec::new();
    if matches!(kind, NodeKind::Trait | NodeKind::Sign) {
        let members = members_at(language, address)?;
        for index in 0..members.traits.len() {
            children.push(address.child(AddressSegment::Traits(index)));
        }
        for index in 0..members.signs.len() {
            children.push(address.child(AddressSegment::Signs(index)));
        }
        for index in 0..members.paradigms.len() {
            children.push(address.child(AddressSegment::Paradigms(index)));
        }
    }
    match kind {
        NodeKind::Trait => {
            let value = trait_at(language, address)?;
            for index in 0..value.blocks.len() {
                children.push(address.child(AddressSegment::Blocks(index)));
            }
        }
        NodeKind::Paradigm => {
            children.push(address.child(AddressSegment::CaseExpression));
        }
        NodeKind::Sign | NodeKind::Block => {
            let entry = NodeEntryV1 {
                id: NodeId::new(conlang_language::IdentityNamespace::Synthetic, 0),
                kind,
                parent: None,
                address: address.clone(),
            };
            for index in 0..items_at(language, &entry)?.len() {
                children.push(address.child(AddressSegment::Items(index)));
            }
        }
        NodeKind::Rule | NodeKind::FeatureRule => {
            let rule = rule_at(language, address)?;
            for index in 0..rule.else_chain.len() {
                children.push(address.child(AddressSegment::RuleElse(index)));
            }
            for index in 0..rule.then_chain.len() {
                children.push(address.child(AddressSegment::RuleThen(index)));
            }
            if let Some(block) = &rule.phon_block {
                push_phon_children(block, address, &mut children);
            }
        }
        NodeKind::PhonBlockNode => {
            let block = phon_container_block(language, address)?;
            push_phon_children(block, address, &mut children);
        }
        NodeKind::Case => {
            let case = case_at(language, address)
                .ok_or_else(|| EditError::FieldMismatch("case address is stale".to_owned()))?;
            for index in 0..case.branches.len() {
                children.push(address.child(AddressSegment::CaseBranches(index)));
            }
        }
        NodeKind::CaseBranch => {
            let branch = case_branch_at(language, address)?;
            match &branch.result {
                Expression::SignFragment(items) | Expression::DimFragment { items, .. } => {
                    for index in 0..items.len() {
                        children.push(address.child(AddressSegment::Items(index)));
                    }
                }
                result if expression_node_kind(result).is_some() => {
                    children.push(address.child(AddressSegment::CaseResult));
                }
                _ => {}
            }
        }
        NodeKind::Application => {
            let application = application_at(language, address)?;
            if application.callee.application().is_some() {
                children.push(address.child(AddressSegment::ApplicationCallee));
            }
            for (index, argument) in application.arguments.iter().enumerate() {
                if matches!(argument.value, SignArgumentValue::Application(_)) {
                    children.push(address.child(AddressSegment::ApplicationArguments(index)));
                }
            }
        }
        _ => {}
    }
    Ok(children)
}

pub(crate) fn delete(
    source: LanguageDocument,
    node_ref: &NodeRef,
) -> Result<LanguageDocument, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "delete");
    let node = ensure_target(&source, node_ref)?.clone();
    if node.kind == NodeKind::Language {
        return Err(EditError::RootImmutable);
    }
    let parent_address = node.address.parent().ok_or(EditError::RootImmutable)?;
    let list_position = Some(address_list_position(&node.address)?);
    let (mut language, mut manifest) = source.into_edit_parts();
    delete_payload(&mut language, &node)?;
    let removed = extract_identity_subtree(&mut manifest, &node.address);
    let removed_ids: BTreeSet<_> = removed.iter().map(|entry| entry.id.clone()).collect();
    manifest
        .refs
        .retain(|binding| !removed_ids.contains(&binding.owner));
    if let Some((key, index)) = list_position {
        shift_list(&mut manifest, &parent_address, key, index + 1, -1);
    }
    finish_edit(language, manifest)
}

pub(crate) fn delete_payload(language: &mut Language, node: &NodeEntryV1) -> Result<(), EditError> {
    let (language, local_address) = language
        .scope_at_address_mut(&node.address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let mut local_node = node.clone();
    local_node.address = NodeAddress(local_address.to_vec());
    let node = &local_node;

    conlang_observability::trace_entry!("changeset::edit", "delete_payload");
    match node.address.0.as_slice() {
        [AddressSegment::DslDeclarations(index)] => {
            language.dsl_decls.remove(*index);
        }
        [AddressSegment::Distribution(index)] => {
            language.distribution.remove(*index);
        }
        [AddressSegment::Traits(index)] => {
            language.traits.remove(*index);
        }
        [AddressSegment::Paradigms(index)] => {
            language.paradigms.remove(*index);
        }
        [AddressSegment::Signs(index)] => {
            language.signs.remove(*index);
        }
        [AddressSegment::Traits(trait_index), AddressSegment::Blocks(block)] => {
            language.traits[*trait_index].blocks.remove(*block);
        }
        [AddressSegment::Traits(trait_index), AddressSegment::Blocks(block), AddressSegment::Items(item)] =>
        {
            language.traits[*trait_index].blocks[*block]
                .items
                .remove(*item);
        }
        [AddressSegment::Signs(sign), AddressSegment::Items(item)] => {
            language.signs[*sign].items.remove(*item);
        }
        path => delete_nested_payload(language, path)?,
    }
    Ok(())
}

pub(crate) fn delete_nested_payload(
    language: &mut Language,
    path: &[AddressSegment],
) -> Result<(), EditError> {
    conlang_observability::trace_entry!("changeset::edit", "delete_nested_payload");
    let address = NodeAddress(path[..path.len() - 1].to_vec());
    match path.last() {
        Some(AddressSegment::RuleElse(index)) => {
            rule_at_mut(language, &address)?.else_chain.remove(*index);
        }
        Some(AddressSegment::RuleThen(index)) => {
            rule_at_mut(language, &address)?.then_chain.remove(*index);
        }
        Some(AddressSegment::PhonLeaf(index)) => {
            match phon_container_block_mut(language, &address)? {
                PhonBlock::Leaf(statements) => {
                    statements.remove(*index);
                }
                _ => {
                    return Err(EditError::FieldMismatch(
                        "phon statement parent is not a Leaf".to_owned(),
                    ))
                }
            }
        }
        Some(AddressSegment::PhonThen(index) | AddressSegment::PhonElse(index)) => {
            match phon_container_block_mut(language, &address)? {
                PhonBlock::Then(elements) | PhonBlock::Else(elements) => {
                    elements.remove(*index);
                }
                _ => {
                    return Err(EditError::FieldMismatch(
                        "phon sub-block parent is not a Then/Else".to_owned(),
                    ))
                }
            }
        }
        Some(AddressSegment::CaseBranches(index)) => {
            case_at_mut(language, &address)?.branches.remove(*index);
        }
        Some(AddressSegment::Items(index)) => {
            let parent = NodeEntryV1 {
                id: NodeId::new(conlang_language::IdentityNamespace::Synthetic, 0),
                kind: NodeKind::CaseBranch,
                parent: None,
                address,
            };
            items_at_mut(language, &parent)?.remove(*index);
        }
        _ => {
            return Err(EditError::FieldMismatch(
                "unsupported delete address".to_owned(),
            ))
        }
    }
    Ok(())
}

pub(crate) fn update(
    source: LanguageDocument,
    node_ref: &NodeRef,
    change: NodeUpdate,
) -> Result<LanguageDocument, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "update");
    let node = ensure_target(&source, node_ref)?.clone();
    let (mut language, mut manifest) = source.into_edit_parts();
    let old_group = item_at_address(&language, &node.address).map(item_group);
    let explicit_ref_field = if let NodeUpdate::PhonPartName(name) = &change {
        conlang_language::identity::rename_phon_part(
            &mut language,
            &manifest.nodes,
            &node.id,
            name,
        )
        .map_err(EditError::FieldMismatch)?;
        None
    } else {
        update_payload(&mut language, &node, change)?
    };
    if let Some(field) = explicit_ref_field {
        manifest.refs.retain(|binding| {
            if binding.owner != node.id {
                return true;
            }
            if field == "case.references" {
                !binding.field.starts_with("case.")
            } else {
                binding.field != field
            }
        });
    }
    sync_identity_descendants(&language, &mut manifest, &node)?;
    if matches!(
        node.kind,
        NodeKind::Sign | NodeKind::Trait | NodeKind::Paradigm | NodeKind::Distribution
    ) {
        reorder_named_container(&mut language, &mut manifest, &node)?;
    } else if let Some(old_group) = old_group {
        let new_group = item_at_address(&language, &node.address)
            .map(item_group)
            .unwrap_or(old_group);
        if old_group != new_group {
            reorder_item(&mut language, &mut manifest, &node, new_group)?;
        }
    }
    finish_edit(language, manifest)
}

/// Reconcile expression descendants after a typed update while retaining the
/// identity of every unchanged `(address, kind)` node. Newly introduced
/// nested applications/cases receive IDs from the active allocator, and
/// removed descendants lose both their node entries and owned references.
pub(crate) fn sync_identity_descendants(
    language: &Language,
    manifest: &mut IdentityManifestV2,
    root: &NodeEntryV1,
) -> Result<(), EditError> {
    conlang_observability::trace_entry!("changeset::edit", "sync_identity_descendants");
    let mut reusable = BTreeMap::new();
    let mut removed_ids = BTreeSet::new();
    manifest.nodes.retain(|entry| {
        let descendant = entry.address.starts_with(&root.address) && entry.address != root.address;
        if descendant {
            reusable.insert((entry.address.clone(), entry.kind), entry.id.clone());
            removed_ids.insert(entry.id.clone());
            false
        } else {
            true
        }
    });
    let mut reused = BTreeSet::new();
    for address in child_addresses(language, &root.address, root.kind)? {
        restore_identity_subtree(
            language,
            manifest,
            &reusable,
            &mut reused,
            &address,
            root.id.clone(),
        )?;
    }
    removed_ids.retain(|id| !reused.contains(id));
    manifest
        .refs
        .retain(|binding| !removed_ids.contains(&binding.owner));
    Ok(())
}

pub(crate) fn restore_identity_subtree(
    language: &Language,
    manifest: &mut IdentityManifestV2,
    reusable: &BTreeMap<(NodeAddress, NodeKind), NodeId>,
    reused: &mut BTreeSet<NodeId>,
    address: &NodeAddress,
    parent: NodeId,
) -> Result<(), EditError> {
    conlang_observability::trace_entry!("changeset::edit", "restore_identity_subtree");
    let kind = kind_at(language, address).ok_or_else(|| {
        EditError::FieldMismatch(format!("updated child at {address:?} is not addressable"))
    })?;
    let id = if let Some(id) = reusable.get(&(address.clone(), kind)) {
        reused.insert(id.clone());
        id.clone()
    } else {
        allocate_id(manifest)?
    };
    manifest.nodes.push(NodeEntryV1 {
        id: id.clone(),
        kind,
        parent: Some(parent),
        address: address.clone(),
    });
    for child in child_addresses(language, address, kind)? {
        restore_identity_subtree(language, manifest, reusable, reused, &child, id.clone())?;
    }
    Ok(())
}

pub(crate) fn update_payload(
    language: &mut Language,
    node: &NodeEntryV1,
    change: NodeUpdate,
) -> Result<Option<String>, EditError> {
    if let NodeUpdate::Rename(name) = &change {
        language
            .rename_declaration_references(&node.address, name)
            .map_err(EditError::FieldMismatch)?;
    }

    let (language, local_address) = language
        .scope_at_address_mut(&node.address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let mut local_node = node.clone();
    local_node.address = NodeAddress(local_address.to_vec());
    let node = &local_node;

    conlang_observability::trace_entry!("changeset::edit", "update_payload");
    match (&node.kind, change) {
        (NodeKind::Trait, NodeUpdate::Exported(value)) => {
            trait_at_mut(language, &node.address)?.exported = value;
            Ok(None)
        }
        (NodeKind::Sign, NodeUpdate::Exported(value)) => {
            sign_at_mut(language, &node.address)?.exported = value;
            Ok(None)
        }
        (NodeKind::Paradigm, NodeUpdate::Exported(value)) => {
            let [AddressSegment::Paradigms(index)] = node.address.0.as_slice() else {
                return Err(field_mismatch(node, "paradigm"));
            };
            language.paradigms[*index].exported = value;
            Ok(None)
        }
        (NodeKind::Sign, NodeUpdate::Rename(name)) => {
            let sign = sign_at_mut(language, &node.address)?;
            let old = std::mem::replace(&mut sign.name, name.clone());
            rewrite_sign_refs(language, &old, &name);
            Ok(None)
        }
        (NodeKind::Trait, NodeUpdate::Rename(name)) => {
            let trait_def = trait_at_mut(language, &node.address)?;
            trait_def.name = name;
            Ok(None)
        }
        (NodeKind::Trait, NodeUpdate::TraitGlobal(value)) => {
            let trait_def = trait_at_mut(language, &node.address)?;
            if value && trait_def.marker {
                return Err(trait_global_marker_conflict(&trait_def.name));
            }
            trait_def.global = value;
            Ok(None)
        }
        (NodeKind::Trait, NodeUpdate::TraitMarker(value)) => {
            let trait_def = trait_at_mut(language, &node.address)?;
            if value && trait_def.global {
                return Err(trait_global_marker_conflict(&trait_def.name));
            }
            trait_def.marker = value;
            Ok(None)
        }
        (NodeKind::Trait, NodeUpdate::TraitTypeParams(value)) => {
            trait_at_mut(language, &node.address)?.type_params = value;
            Ok(None)
        }
        (NodeKind::DslDeclaration, NodeUpdate::DslDeclaration(value)) => {
            let [AddressSegment::DslDeclarations(index)] = node.address.0.as_slice() else {
                return Err(field_mismatch(node, "dsl declaration"));
            };
            language.dsl_decls[*index] = value;
            Ok(None)
        }
        (NodeKind::Distribution, NodeUpdate::Distribution { key, value }) => {
            let [AddressSegment::Distribution(index)] = node.address.0.as_slice() else {
                return Err(field_mismatch(node, "distribution"));
            };
            language.distribution[*index] = (key, value);
            Ok(None)
        }
        (NodeKind::Definition, NodeUpdate::DefinitionPath(value)) => {
            definition_at_mut(language, &node.address)?.path = value;
            Ok(None)
        }
        (NodeKind::Definition, NodeUpdate::DefinitionValue(value)) => {
            let def = definition_at_mut(language, &node.address)?;
            let field = (def.path == "origin").then_some("origin".to_owned());
            def.value = value;
            Ok(field)
        }
        (NodeKind::Rule | NodeKind::FeatureRule, NodeUpdate::RuleBody(value)) => {
            let rule = rule_at_mut(language, &node.address)?;
            reject_flat_field_on_phon_block(rule, "body")?;
            rule.body = value;
            Ok(None)
        }
        (NodeKind::Rule | NodeKind::FeatureRule, NodeUpdate::RuleName(value)) => {
            rule_at_mut(language, &node.address)?.name = value;
            Ok(None)
        }
        // `stage` **不**在閘門之列:structured block 的 stratum 標記有 surface 形
        // (block 內 `stage:` 一行,printer/parser 兩側皆已接),故編輯真的落地。
        (NodeKind::Rule | NodeKind::FeatureRule, NodeUpdate::RuleStage(value)) => {
            rule_at_mut(language, &node.address)?.stage = value;
            Ok(None)
        }
        (NodeKind::Rule | NodeKind::FeatureRule, NodeUpdate::RuleDimension(value)) => {
            let rule = rule_at_mut(language, &node.address)?;
            reject_flat_field_on_phon_block(rule, "dim")?;
            rule.dim = value;
            Ok(None)
        }
        (
            NodeKind::RuleElseBranch | NodeKind::RuleThenBranch,
            NodeUpdate::RuleBranchBody(value),
        ) => {
            set_rule_branch(language, &node.address, value)?;
            Ok(None)
        }
        (NodeKind::Sense, NodeUpdate::SenseGloss(value)) => {
            match item_at_address_mut(language, &node.address)? {
                SignItem::Sense(sense) => sense.gloss = value,
                _ => return Err(field_mismatch(node, "sense")),
            }
            Ok(None)
        }
        (NodeKind::SenseEdge, NodeUpdate::SenseEdgeKind(value)) => {
            match item_at_address_mut(language, &node.address)? {
                SignItem::SenseEdge(edge) => edge.kind = value,
                _ => return Err(field_mismatch(node, "sense edge")),
            }
            Ok(None)
        }
        (NodeKind::SenseEdge, NodeUpdate::SenseEdgeTransparency(value)) => {
            match item_at_address_mut(language, &node.address)? {
                SignItem::SenseEdge(edge) => edge.transparency = value,
                _ => return Err(field_mismatch(node, "sense edge")),
            }
            Ok(None)
        }
        (NodeKind::PhonStatement, NodeUpdate::RuleBranchBody(value)) => {
            reject_stage_statement(&value)?;
            *phon_statement_at_mut(language, &node.address)? = value;
            Ok(None)
        }
        (NodeKind::Rule | NodeKind::FeatureRule, NodeUpdate::Propagate(value)) => {
            let rule = rule_at_mut(language, &node.address)?;
            if rule.phon_block.is_none() {
                return Err(EditError::FieldMismatch(
                    "`propagate` applies to a phon block rule".to_owned(),
                ));
            }
            rule.propagate = value;
            Ok(None)
        }
        (NodeKind::PhonBlockNode, NodeUpdate::Propagate(value)) => {
            // Wrap/unwrap the element in place. `Propagate` contributes no address
            // segment, so child identities are untouched by this toggle.
            let slot = phon_element_raw_mut(language, &node.address)?;
            let current = std::mem::replace(slot, PhonBlock::Leaf(Vec::new()));
            let bare = match current {
                PhonBlock::Propagate(inner) => *inner,
                other => other,
            };
            *slot = if value {
                PhonBlock::Propagate(Box::new(bare))
            } else {
                bare
            };
            Ok(None)
        }
        (NodeKind::Slot, NodeUpdate::SlotName(value)) => {
            let old = slot_at_mut(language, &node.address)?.name.clone();
            let scope = slot_rename_scope(language, node, &old)?;
            slot_at_mut(language, &node.address)?.name = value.clone();
            rewrite_slot_consumers(language, &scope, &old, &value);
            Ok(None)
        }
        (NodeKind::PhonPart, NodeUpdate::PhonPartTemplate(value)) => {
            let SignItem::PhonPart(part) = item_at_address_mut(language, &node.address)? else {
                return Err(field_mismatch(node, "phon part"));
            };
            part.template = value;
            Ok(None)
        }
        (NodeKind::Slot, NodeUpdate::SlotConstraint(value)) => {
            slot_at_mut(language, &node.address)?.constraint = value;
            Ok(Some("slot.constraint".to_owned()))
        }
        (NodeKind::Slot, NodeUpdate::SlotOptional(value)) => {
            slot_at_mut(language, &node.address)?.optional = value;
            Ok(None)
        }
        (NodeKind::TraitUse, NodeUpdate::TraitUse { name, block }) => {
            let (name, args) = parse_belongs_target(&name);
            *item_at_address_mut(language, &node.address)? = SignItem::TraitMount {
                name,
                kind: conlang_language::TraitMountKind::from_block(block),
                args,
            };
            Ok(Some("trait_use.name".to_owned()))
        }
        (NodeKind::Belongs, NodeUpdate::Belongs(value)) => {
            let (name, args) = parse_belongs_target(&value);
            *item_at_address_mut(language, &node.address)? = SignItem::TraitMount {
                name,
                kind: conlang_language::TraitMountKind::Declaration,
                args,
            };
            Ok(Some("belongs".to_owned()))
        }
        (NodeKind::FeatureDeclaration, NodeUpdate::FeatureDeclaration(value)) => {
            *item_at_address_mut(language, &node.address)? = SignItem::FeatureDecl(value);
            Ok(None)
        }
        (NodeKind::FeatureValue, NodeUpdate::FeatureValue(value)) => {
            *item_at_address_mut(language, &node.address)? = SignItem::FeatureValue(value);
            Ok(None)
        }
        (NodeKind::FeatureValue, NodeUpdate::FeatureAssignment(value)) => {
            // 只動值:維度與特徵名是這個節點的身分,改名要走 rename 通道。
            match item_at_address_mut(language, &node.address)? {
                // `.chg` 的 `value = "X"` 維持既有語意:設成單元素值域(已定案)。
                // 多候選的未定案值域走整節點替換 `NodeUpdate::FeatureValue`。
                SignItem::FeatureValue(existing) => existing.values = vec![value],
                _ => {
                    return Err(EditError::FieldMismatch(
                        "node is not a feature assignment".to_owned(),
                    ))
                }
            }
            Ok(None)
        }
        (NodeKind::SlotFeatureBinding, NodeUpdate::SlotFeatureBinding(value)) => {
            *item_at_address_mut(language, &node.address)? = SignItem::SlotFeatureBinding(value);
            Ok(None)
        }
        (NodeKind::SlotMap, NodeUpdate::SlotMap(value)) => {
            let field = matches!(
                value,
                SlotMapOp::AutoFill { .. } | SlotMapOp::AutoFillCall { .. }
            )
            .then_some("slot_map.autofill".to_owned());
            *item_at_address_mut(language, &node.address)? = SignItem::SlotMap(value);
            Ok(field)
        }
        (NodeKind::RoleDeclaration, NodeUpdate::RoleDeclaration(value)) => {
            *item_at_address_mut(language, &node.address)? = SignItem::RoleDecl(value);
            Ok(Some("role.constraint".to_owned()))
        }
        (NodeKind::RoleBinding, NodeUpdate::RoleBinding(value)) => {
            *item_at_address_mut(language, &node.address)? = SignItem::RoleBinding(value);
            Ok(None)
        }
        (NodeKind::Case, NodeUpdate::CaseSelection(value)) => {
            set_case_selection(case_at_mut(language, &node.address)?, value)?;
            Ok(None)
        }
        (NodeKind::Case, NodeUpdate::CaseMatchFeatures(value)) => {
            case_at_mut(language, &node.address)?.match_features = value;
            Ok(None)
        }
        (NodeKind::Paradigm, NodeUpdate::Rename(name)) => {
            let [AddressSegment::Paradigms(index)] = node.address.0.as_slice() else {
                return Err(field_mismatch(node, "paradigm"));
            };
            let old = std::mem::replace(&mut language.paradigms[*index].name, name.clone());
            rewrite_sign_refs(language, &old, &name);
            Ok(None)
        }
        (
            NodeKind::Case,
            NodeUpdate::CaseHeader {
                selection,
                expected,
                scrutinee,
                match_features,
                name,
            },
        ) => {
            let case = case_at_mut(language, &node.address)?;
            set_case_selection(case, selection)?;
            case.expected = expected;
            case.scrutinee = scrutinee;
            case.match_features = match_features;
            case.name = name;
            Ok(None)
        }
        (NodeKind::CaseBranch, NodeUpdate::CaseBranch(value)) => {
            *case_branch_at_mut(language, &node.address)? = value;
            Ok(Some("case.references".to_owned()))
        }
        (NodeKind::CaseBranch, NodeUpdate::CaseCondition(value)) => {
            case_branch_at_mut(language, &node.address)?.condition = value;
            Ok(None)
        }
        (NodeKind::Application, NodeUpdate::SignApplication(value)) => {
            *application_at_mut(language, &node.address)? = value;
            Ok(Some("application.callee".to_owned()))
        }
        (NodeKind::Case | NodeKind::Application, NodeUpdate::ExpressionItem(value)) => {
            let target = item_at_address_mut(language, &node.address)?;
            if !matches!(
                &*target,
                SignItem::SignExpression(_)
                    | SignItem::FeatureExpression(_)
                    | SignItem::RoleExpression(_)
            ) || !matches!(
                &value,
                SignItem::SignExpression(_)
                    | SignItem::FeatureExpression(_)
                    | SignItem::RoleExpression(_)
            ) || item_kind(&value) != node.kind
            {
                return Err(field_mismatch(node, "expression item"));
            }
            *target = value;
            Ok(Some("case.references".to_owned()))
        }
        (NodeKind::Rule | NodeKind::FeatureRule, NodeUpdate::PhonBlockRoot(value)) => {
            let rule = rule_at_mut(language, &node.address)?;
            if rule.dim != Dim::Phon {
                return Err(EditError::FieldMismatch(
                    "structured phon blocks apply only to phon rules".to_owned(),
                ));
            }
            if rule.name.is_none() {
                return Err(EditError::FieldMismatch(
                    "a structured phon block requires a named rule".to_owned(),
                ));
            }
            rule.phon_block = Some(value);
            rule.body.clear();
            rule.else_chain.clear();
            rule.then_chain.clear();
            Ok(None)
        }
        (NodeKind::Constraint, NodeUpdate::Constraint(value)) => {
            *item_at_address_mut(language, &node.address)? = SignItem::Constraint(value);
            Ok(None)
        }
        _ => Err(field_mismatch(node, "update variant")),
    }
}

/// Keep the typed fallback condition coupled to its selection keyword.
///
/// A selection-only edit is an identity-preserving header edit, so its
/// existing fallback branch must become `base`/`else` with the header rather
/// than leaving an AST that cannot be printed and parsed canonically.
pub(crate) fn set_case_selection(
    case: &mut conlang_language::TypedCase,
    selection: conlang_language::CaseSelection,
) -> Result<(), EditError> {
    conlang_observability::trace_entry!("changeset::edit", "set_case_selection");
    if case.selection == selection {
        return Ok(());
    }
    if selection == conlang_language::CaseSelection::Accumulate
        && case.branches.iter().any(|branch| {
            matches!(branch.condition, conlang_language::CaseCondition::Base)
                && matches!(branch.result, Expression::ImplicitBase)
        })
    {
        return Err(EditError::FieldMismatch(
            "cannot change `case` to `when` while `base:` is empty; give the fallback a context fragment or remove it first"
                .to_owned(),
        ));
    }
    for branch in &mut case.branches {
        branch.condition = match (&branch.condition, selection) {
            (
                conlang_language::CaseCondition::Else,
                conlang_language::CaseSelection::FirstMatch,
            ) => conlang_language::CaseCondition::Base,
            (
                conlang_language::CaseCondition::Base,
                conlang_language::CaseSelection::Accumulate,
            ) => conlang_language::CaseCondition::Else,
            (condition, _) => condition.clone(),
        };
    }
    case.selection = selection;
    Ok(())
}

pub(crate) fn trait_global_marker_conflict(name: &str) -> EditError {
    let mut report = ValidationReport::new();
    report.push(Diagnostic::new(
        Severity::Error,
        "TRAIT_GLOBAL_MARKER_CONFLICT",
        format!("trait {name:?} cannot be both `global trait` and `marker trait`"),
    ));
    EditError::Validation(Box::new(report))
}

pub(crate) fn reorder_named_container(
    language: &mut Language,
    manifest: &mut IdentityManifestV2,
    node: &NodeEntryV1,
) -> Result<(), EditError> {
    let parent_address = node.address.parent().unwrap_or_default();
    let (language, local_address) = language
        .scope_at_address_mut(&node.address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let mut local_node = node.clone();
    local_node.address = NodeAddress(local_address.to_vec());
    let node = &local_node;

    conlang_observability::trace_entry!("changeset::edit", "reorder_named_container");
    let (key, old_index, new_index) = match node.address.0.as_slice() {
        [AddressSegment::Distribution(index)] => {
            let value = language.distribution.remove(*index);
            let new_index = language
                .distribution
                .iter()
                .position(|item| item > &value)
                .unwrap_or(language.distribution.len());
            language.distribution.insert(new_index, value);
            (ListKey::Distribution, *index, new_index)
        }
        [AddressSegment::Signs(index)] => {
            let value = language.signs.remove(*index);
            let new_index = language
                .signs
                .iter()
                .position(|item| item.name > value.name)
                .unwrap_or(language.signs.len());
            language.signs.insert(new_index, value);
            (ListKey::Signs, *index, new_index)
        }
        [AddressSegment::Paradigms(index)] => {
            let value = language.paradigms.remove(*index);
            let new_index = language
                .paradigms
                .iter()
                .position(|item| item.name > value.name)
                .unwrap_or(language.paradigms.len());
            language.paradigms.insert(new_index, value);
            (ListKey::Paradigms, *index, new_index)
        }
        [AddressSegment::Traits(index)] => {
            let value = language.traits.remove(*index);
            let value_key = (!value.global, value.name.clone());
            let new_index = language
                .traits
                .iter()
                .position(|item| (!item.global, item.name.clone()) > value_key)
                .unwrap_or(language.traits.len());
            language.traits.insert(new_index, value);
            (ListKey::Traits, *index, new_index)
        }
        _ => return Ok(()),
    };
    if old_index == new_index {
        return Ok(());
    }
    move_manifest_prefix(manifest, &parent_address, key, old_index, new_index);
    Ok(())
}

pub(crate) fn move_manifest_prefix(
    manifest: &mut IdentityManifestV2,
    parent: &NodeAddress,
    key: ListKey,
    old_index: usize,
    new_index: usize,
) {
    let old_prefix = parent.child(segment(key, old_index));
    let mut subtree = extract_identity_subtree(manifest, &old_prefix);
    shift_list(manifest, parent, key, old_index + 1, -1);
    shift_list(manifest, parent, key, new_index, 1);
    let new_prefix = parent.child(segment(key, new_index));
    for entry in &mut subtree {
        let suffix = entry.address.0[old_prefix.0.len()..].to_vec();
        entry.address.0 = new_prefix.0.clone();
        entry.address.0.extend(suffix);
    }
    manifest.nodes.extend(subtree);
}

pub(crate) fn reorder_item(
    language: &mut Language,
    manifest: &mut IdentityManifestV2,
    node: &NodeEntryV1,
    new_group: u16,
) -> Result<(), EditError> {
    conlang_observability::trace_entry!("changeset::edit", "reorder_item");
    let parent_address = node
        .address
        .parent()
        .ok_or_else(|| field_mismatch(node, "parent"))?;
    let parent = manifest
        .nodes
        .iter()
        .find(|entry| entry.address == parent_address)
        .cloned()
        .ok_or_else(|| field_mismatch(node, "parent"))?;
    let (_, old_index) = address_list_position(&node.address)?;
    let value = items_at_mut(language, &parent)?.remove(old_index);
    let old_prefix = node.address.clone();
    let mut subtree = extract_identity_subtree(manifest, &old_prefix);
    shift_list(manifest, &parent.address, ListKey::Items, old_index + 1, -1);
    let items = items_at(language, &parent)?;
    let new_index = items
        .iter()
        .position(|item| item_group(item) > new_group)
        .unwrap_or(items.len());
    shift_list(manifest, &parent.address, ListKey::Items, new_index, 1);
    items_at_mut(language, &parent)?.insert(new_index, value);
    let new_prefix = parent.address.child(AddressSegment::Items(new_index));
    for entry in &mut subtree {
        let suffix = entry.address.0[old_prefix.0.len()..].to_vec();
        entry.address.0 = new_prefix.0.clone();
        entry.address.0.extend(suffix);
    }
    manifest.nodes.extend(subtree);
    Ok(())
}

pub(crate) fn move_node(
    source: LanguageDocument,
    node_ref: &NodeRef,
    new_parent_ref: &NodeRef,
    anchor: &Anchor,
) -> Result<LanguageDocument, EditError> {
    conlang_observability::trace_entry!("changeset::edit", "move_node");
    let node = ensure_target(&source, node_ref)?.clone();
    let new_parent = ensure_target(&source, new_parent_ref)?.clone();
    if node.kind == NodeKind::Language {
        return Err(EditError::RootImmutable);
    }
    if new_parent.address.starts_with(&node.address) {
        return Err(EditError::Cycle);
    }
    let detached = detached_at(source.language(), &node)?;
    let old_parent_address = node.address.parent().ok_or(EditError::RootImmutable)?;
    let (old_key, old_index) = address_list_position(&node.address)?;
    let (mut language, mut manifest) = source.into_edit_parts();
    let identity_subtree = extract_identity_subtree(&mut manifest, &node.address);
    delete_payload(&mut language, &node)?;
    shift_list(
        &mut manifest,
        &old_parent_address,
        old_key,
        old_index + 1,
        -1,
    );

    let current_parent = manifest
        .nodes
        .iter()
        .find(|entry| entry.id == new_parent.id)
        .cloned()
        .ok_or_else(|| EditError::TargetNotFound(new_parent_ref.clone()))?;
    let (key, index, new_address) =
        insertion_site(&language, &manifest, &current_parent, anchor, &detached)?;
    shift_list(&mut manifest, &current_parent.address, key, index, 1);
    insert_payload_preserving_runtime(&mut language, &current_parent, index, detached)?;
    attach_identity_subtree(
        &mut manifest,
        identity_subtree,
        &node.address,
        &new_address,
        &current_parent.id,
    );
    finish_edit(language, manifest)
}

pub(crate) fn detached_at(
    language: &Language,
    node: &NodeEntryV1,
) -> Result<DetachedNode, EditError> {
    let (language, local_address) = language
        .scope_at_address(&node.address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let mut local_node = node.clone();
    local_node.address = NodeAddress(local_address.to_vec());
    let node = &local_node;

    conlang_observability::trace_entry!("changeset::edit", "detached_at");
    match node.address.0.as_slice() {
        [AddressSegment::DslDeclarations(index)] => Ok(DetachedNode::DslDeclaration(
            language.dsl_decls[*index].clone(),
        )),
        [AddressSegment::Traits(index)] => Ok(DetachedNode::Trait(language.traits[*index].clone())),
        [AddressSegment::Paradigms(index)] => {
            Ok(DetachedNode::Paradigm(language.paradigms[*index].clone()))
        }
        [AddressSegment::Signs(index)] => Ok(DetachedNode::Sign(language.signs[*index].clone())),
        [AddressSegment::Traits(trait_index), AddressSegment::Blocks(block)] => Ok(
            DetachedNode::Block(language.traits[*trait_index].blocks[*block].clone()),
        ),
        [AddressSegment::Traits(trait_index), AddressSegment::Blocks(block), AddressSegment::Items(item)] => {
            Ok(DetachedNode::Item(
                language.traits[*trait_index].blocks[*block].items[*item].clone(),
            ))
        }
        [AddressSegment::Signs(sign), AddressSegment::Items(item)] => Ok(DetachedNode::Item(
            language.signs[*sign].items[*item].clone(),
        )),
        // Language 根沒有「拆下來」的形式——它就是文件本身。**回錯誤而非算術溢位**:
        // 先前這裡直接 `path.len() - 1`,拿根節點呼叫會 panic(§4 禁 panic;溢位同類)。
        // 之前沒暴露是因為沒有呼叫端用根節點問過。
        [] => Err(field_mismatch(node, "move")),
        path => {
            let parent = NodeAddress(path[..path.len() - 1].to_vec());
            match path.last() {
                Some(AddressSegment::RuleElse(index)) => Ok(DetachedNode::RuleElseBranch(
                    rule_at(language, &parent)?.else_chain[*index].clone(),
                )),
                Some(AddressSegment::RuleThen(index)) => Ok(DetachedNode::RuleThenBranch(
                    rule_at(language, &parent)?.then_chain[*index].clone(),
                )),
                Some(AddressSegment::CaseBranches(index)) => Ok(DetachedNode::CaseBranch(
                    case_at(language, &parent)
                        .ok_or_else(|| field_mismatch(node, "move"))?
                        .branches
                        .get(*index)
                        .cloned()
                        .ok_or_else(|| field_mismatch(node, "move"))?,
                )),
                Some(AddressSegment::Items(index)) => {
                    let parent_entry = NodeEntryV1 {
                        id: NodeId::new(conlang_language::IdentityNamespace::Synthetic, 0),
                        kind: NodeKind::CaseBranch,
                        parent: None,
                        address: parent,
                    };
                    Ok(DetachedNode::Item(
                        items_at(language, &parent_entry)?
                            .get(*index)
                            .cloned()
                            .ok_or_else(|| field_mismatch(node, "move"))?,
                    ))
                }
                Some(AddressSegment::PhonLeaf(index)) => {
                    match phon_container_block(language, &parent)? {
                        PhonBlock::Leaf(statements) => Ok(DetachedNode::PhonStatement(
                            statements
                                .get(*index)
                                .cloned()
                                .ok_or_else(|| field_mismatch(node, "move"))?,
                        )),
                        _ => Err(field_mismatch(node, "move")),
                    }
                }
                Some(AddressSegment::PhonThen(index) | AddressSegment::PhonElse(index)) => {
                    let elements = match phon_container_block(language, &parent)? {
                        PhonBlock::Then(elements) | PhonBlock::Else(elements) => elements,
                        _ => return Err(field_mismatch(node, "move")),
                    };
                    Ok(DetachedNode::PhonBlockNode(
                        elements
                            .get(*index)
                            .cloned()
                            .ok_or_else(|| field_mismatch(node, "move"))?,
                    ))
                }
                _ => Err(field_mismatch(node, "move")),
            }
        }
    }
}

pub(crate) fn insert_payload_preserving_runtime(
    language: &mut Language,
    parent: &NodeEntryV1,
    index: usize,
    subtree: DetachedNode,
) -> Result<(), EditError> {
    if matches!(parent.kind, NodeKind::Trait | NodeKind::Sign)
        && matches!(
            subtree,
            DetachedNode::Trait(_) | DetachedNode::Sign(_) | DetachedNode::Paradigm(_)
        )
    {
        let mut local_parent = parent.clone();
        local_parent.kind = NodeKind::Language;
        local_parent.address = NodeAddress::root();
        return insert_payload_preserving_runtime(
            members_at_mut(language, &parent.address)?,
            &local_parent,
            index,
            subtree,
        );
    }

    conlang_observability::trace_entry!("changeset::edit", "insert_payload_preserving_runtime");
    match subtree {
        DetachedNode::Sign(value) if parent.kind == NodeKind::Language => {
            language.signs.insert(index, value);
            Ok(())
        }
        DetachedNode::Paradigm(value) if parent.kind == NodeKind::Language => {
            language.paradigms.insert(index, value);
            Ok(())
        }
        DetachedNode::Item(value)
            if matches!(
                parent.kind,
                NodeKind::Sign | NodeKind::Block | NodeKind::CaseBranch
            ) =>
        {
            items_at_mut(language, parent)?.insert(index, value);
            Ok(())
        }
        other => insert_payload(language, parent, index, other),
    }
}

pub(crate) mod model;

pub(crate) mod snapshot;

pub(crate) mod access;

pub(crate) mod references;
