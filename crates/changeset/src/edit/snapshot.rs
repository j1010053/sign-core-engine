//! Stable snapshots, diff ordering, and edit records.
//! Debug: set `CONLANG_LOG=changeset::edit::snapshot=debug` in the host.

use crate::edit::access::{
    application_at, case_at, case_branch_at, expression_case, item_at_address, rule_at,
};
use crate::edit::model::{
    Anchor, LanguageDiff, LanguageDiffEntry, NodeSnapshot, PrimitiveEdit, PrimitiveKind,
    PrimitiveRecord, RecordDiagnostic,
};
use conlang_language::{
    AddressSegment, BinaryConstraint, CaseBranch, Expression, Language, LanguageDocument,
    NodeAddress, NodeEntryV1, NodeId, NodeKind, NodeRef, SignApplication, SignArgumentValue,
    SignItem, TypedCase, ValidationReport,
};
use std::collections::{BTreeMap, BTreeSet};

impl LanguageDiff {
    pub fn between(before: &LanguageDocument, after: &LanguageDocument) -> LanguageDiff {
        let old = snapshots(before);
        let new = snapshots(after);
        let common: BTreeSet<_> = old
            .keys()
            .filter(|id| new.contains_key(*id))
            .cloned()
            .collect();
        let old_ranks = sibling_ranks(&old, &common);
        let new_ranks = sibling_ranks(&new, &common);
        let mut entries = Vec::new();
        let ids: BTreeSet<_> = old.keys().chain(new.keys()).cloned().collect();
        for id in ids {
            match (old.get(&id), new.get(&id)) {
                (None, Some(after)) => entries.push(LanguageDiffEntry::Inserted(after.clone())),
                (Some(before), None) => entries.push(LanguageDiffEntry::Deleted(before.clone())),
                (Some(before), Some(after)) => {
                    if before.parent != after.parent || old_ranks.get(&id) != new_ranks.get(&id) {
                        entries.push(LanguageDiffEntry::Moved {
                            before: before.clone(),
                            after: after.clone(),
                        });
                    }
                    if before.value != after.value || before.kind != after.kind {
                        entries.push(LanguageDiffEntry::Updated {
                            before: before.clone(),
                            after: after.clone(),
                        });
                    }
                }
                (None, None) => unreachable!(),
            }
        }
        LanguageDiff { entries }
    }
}

pub(crate) fn sibling_ranks(
    snapshots: &BTreeMap<NodeId, NodeSnapshot>,
    common: &BTreeSet<NodeId>,
) -> BTreeMap<NodeId, usize> {
    let mut sequences: BTreeMap<(Option<NodeId>, u8), Vec<&NodeSnapshot>> = BTreeMap::new();
    for (id, snapshot) in snapshots {
        if common.contains(id) {
            let tag = sequence_tag(&snapshot.address);
            // Distribution, Trait, and Sign order is a canonical-printing
            // concern, not a semantic Move. A rename/key update may change
            // their rendered order while every node retains the same parent.
            if matches!(tag, 2..=4 | 17) {
                continue;
            }
            sequences
                .entry((snapshot.parent.clone(), tag))
                .or_default()
                .push(snapshot);
        }
    }
    let mut ranks = BTreeMap::new();
    for values in sequences.values_mut() {
        values.sort_by(|left, right| left.address.cmp(&right.address));
        for (rank, value) in values.iter().enumerate() {
            ranks.insert(value.id.clone(), rank);
        }
    }
    ranks
}

pub(crate) fn sequence_tag(address: &NodeAddress) -> u8 {
    match address.0.last() {
        None => 0,
        Some(AddressSegment::DslDeclarations(_)) => 1,
        Some(AddressSegment::Distribution(_)) => 2,
        Some(AddressSegment::Traits(_)) => 3,
        Some(AddressSegment::Signs(_)) => 4,
        Some(AddressSegment::Blocks(_)) => 5,
        Some(AddressSegment::Items(_)) => 6,
        Some(AddressSegment::RuleElse(_)) => 7,
        Some(AddressSegment::RuleThen(_)) => 8,
        // 9 = 已刪的 V1 `RealizationBranches`;序號留空,不重編以免動到既有相對次序。
        Some(AddressSegment::CaseExpression) => 10,
        Some(AddressSegment::CaseBranches(_)) => 11,
        Some(AddressSegment::CaseResult) => 12,
        Some(AddressSegment::ApplicationArguments(_)) => 13,
        Some(AddressSegment::PhonLeaf(_)) => 14,
        Some(AddressSegment::PhonThen(_)) => 15,
        Some(AddressSegment::PhonElse(_)) => 16,
        Some(AddressSegment::Paradigms(_)) => 17,
        Some(AddressSegment::ApplicationCallee) => 18,
    }
}

pub(crate) fn primitive_kind(edit: &PrimitiveEdit) -> PrimitiveKind {
    match edit {
        PrimitiveEdit::Insert { .. } => PrimitiveKind::Insert,
        PrimitiveEdit::Delete { .. } => PrimitiveKind::Delete,
        PrimitiveEdit::Update { .. } => PrimitiveKind::Update,
        PrimitiveEdit::Move { .. } => PrimitiveKind::Move,
    }
}

pub(crate) fn edit_target(edit: &PrimitiveEdit) -> Option<NodeRef> {
    match edit {
        PrimitiveEdit::Insert { .. } => None,
        PrimitiveEdit::Delete { node }
        | PrimitiveEdit::Update { node, .. }
        | PrimitiveEdit::Move { node, .. } => Some(node.clone()),
    }
}

pub(crate) fn edit_parent(edit: &PrimitiveEdit) -> Option<NodeRef> {
    match edit {
        PrimitiveEdit::Insert { parent, .. } => Some(parent.clone()),
        PrimitiveEdit::Move { new_parent, .. } => Some(new_parent.clone()),
        _ => None,
    }
}

pub(crate) fn edit_anchor(edit: &PrimitiveEdit) -> Option<Anchor> {
    match edit {
        PrimitiveEdit::Insert { anchor, .. } | PrimitiveEdit::Move { anchor, .. } => {
            Some(anchor.clone())
        }
        _ => None,
    }
}

pub(crate) fn primitive_record(
    before: &LanguageDocument,
    after: &LanguageDocument,
    edit: &PrimitiveEdit,
    validation: &ValidationReport,
) -> PrimitiveRecord {
    let operation = primitive_kind(edit);
    let target = edit_target(edit);
    let parent = edit_parent(edit);
    let anchor = edit_anchor(edit);
    let before_snapshot = target
        .as_ref()
        .and_then(|reference| snapshot_for(before, reference));
    let diff = LanguageDiff::between(before, after);
    let allocated_ids = diff
        .entries
        .iter()
        .filter_map(|entry| match entry {
            LanguageDiffEntry::Inserted(node) => Some(node.id.clone()),
            _ => None,
        })
        .collect::<Vec<_>>();
    let deleted_ids = diff
        .entries
        .iter()
        .filter_map(|entry| match entry {
            LanguageDiffEntry::Deleted(node) => Some(node.id.clone()),
            _ => None,
        })
        .collect::<Vec<_>>();
    let moved_ids = diff
        .entries
        .iter()
        .filter_map(|entry| match entry {
            LanguageDiffEntry::Moved { after, .. } => Some(after.id.clone()),
            _ => None,
        })
        .collect::<Vec<_>>();
    let after_snapshot = target
        .as_ref()
        .and_then(|reference| snapshot_for(after, reference));
    PrimitiveRecord {
        operation,
        target,
        parent,
        anchor,
        before: before_snapshot,
        after: after_snapshot,
        allocated_ids,
        deleted_ids,
        moved_ids,
        diagnostics: validation
            .diagnostics()
            .iter()
            .map(|diagnostic| RecordDiagnostic {
                severity: diagnostic.severity,
                code: diagnostic.code.to_owned(),
                message: diagnostic.message.clone(),
            })
            .collect(),
        diff,
    }
}

pub(crate) fn snapshots(document: &LanguageDocument) -> BTreeMap<NodeId, NodeSnapshot> {
    conlang_observability::trace_entry!("changeset::edit::snapshot", "snapshots");
    document
        .identities()
        .nodes
        .iter()
        .map(|entry| {
            (
                entry.id.clone(),
                NodeSnapshot {
                    id: entry.id.clone(),
                    kind: entry.kind,
                    parent: entry.parent.clone(),
                    address: entry.address.clone(),
                    value: debug_value(document.language(), entry),
                },
            )
        })
        .collect()
}

/// Read-only snapshots of every locally owned source node, in identity order.
/// The values are diagnostic summaries suitable for authoring target pickers;
/// mutation still goes through parsed and replayed `.chg` statements.
pub fn source_node_snapshots(document: &LanguageDocument) -> Vec<NodeSnapshot> {
    conlang_observability::trace_entry!("changeset::edit::snapshot", "source_node_snapshots");
    snapshots(document).into_values().collect()
}

pub(crate) fn snapshot_for(
    document: &LanguageDocument,
    reference: &NodeRef,
) -> Option<NodeSnapshot> {
    conlang_observability::trace_entry!("changeset::edit::snapshot", "snapshot_for");
    snapshot_by_id(document, &reference.id).filter(|snapshot| snapshot.kind == reference.expected)
}

pub(crate) fn snapshot_by_id(document: &LanguageDocument, id: &NodeId) -> Option<NodeSnapshot> {
    conlang_observability::trace_entry!("changeset::edit::snapshot", "snapshot_by_id");
    snapshots(document).remove(id)
}

pub(crate) fn debug_value(language: &Language, entry: &NodeEntryV1) -> String {
    let Some((language, address)) = language.scope_at_address(&entry.address.0) else {
        return "<invalid scope>".into();
    };
    let mut local_entry = entry.clone();
    local_entry.address = NodeAddress(address.to_vec());
    let entry = &local_entry;

    match entry.address.0.as_slice() {
        [] => "Language".to_owned(),
        [AddressSegment::DslDeclarations(index)] => format!("{:?}", language.dsl_decls[*index]),
        [AddressSegment::Distribution(index)] => format!("{:?}", language.distribution[*index]),
        [AddressSegment::Traits(index)] => {
            let value = &language.traits[*index];
            format!("Trait(name={:?},global={})", value.name, value.global)
        }
        [AddressSegment::Paradigms(index)] => {
            format!("Paradigm(name={:?})", language.paradigms[*index].name)
        }
        [AddressSegment::Signs(index)] => {
            format!("Sign(name={:?})", language.signs[*index].name)
        }
        [AddressSegment::Traits(_), AddressSegment::Blocks(_)] => "Block".to_owned(),
        address if item_at_address(language, &NodeAddress(address.to_vec())).is_some() => {
            match item_at_address(language, &NodeAddress(address.to_vec())).unwrap() {
                SignItem::Rule(rule) | SignItem::FeatureRule(rule) => format!(
                    "Rule(body={:?},stage={:?},dim={:?})",
                    rule.body, rule.stage, rule.dim
                ),
                SignItem::Realization(_) => "Realization".to_owned(),
                SignItem::SignExpression(expression) => expression_case(&expression.expression)
                    .map(case_header_value)
                    .unwrap_or_else(|| expression_value(&expression.expression)),
                SignItem::FeatureExpression(expression) => format!(
                    "FeatureExpression(dim={:?},name={:?},value={})",
                    expression.dim,
                    expression.name,
                    expression_value(&expression.expression)
                ),
                SignItem::RoleExpression(expression) => format!(
                    "RoleExpression(name={:?},value={})",
                    expression.name,
                    expression_value(&expression.expression)
                ),
                SignItem::Constraint(constraint) => constraint_value(constraint),
                item => format!("{item:?}"),
            }
        }
        address => {
            let parent = NodeAddress(address[..address.len() - 1].to_vec());
            match address.last() {
                Some(AddressSegment::RuleElse(index)) => format!(
                    "{:?}",
                    rule_at(language, &parent)
                        .ok()
                        .and_then(|rule| rule.else_chain.get(*index))
                ),
                Some(AddressSegment::RuleThen(index)) => format!(
                    "{:?}",
                    rule_at(language, &parent)
                        .ok()
                        .and_then(|rule| rule.then_chain.get(*index))
                ),
                Some(AddressSegment::CaseExpression) => case_at(language, &entry.address)
                    .map(case_header_value)
                    .unwrap_or_else(|| "<unavailable>".to_owned()),
                Some(AddressSegment::CaseBranches(_)) => case_branch_at(language, &entry.address)
                    .map(case_branch_value)
                    .unwrap_or_else(|_| "<unavailable>".to_owned()),
                Some(AddressSegment::CaseResult) => match entry.kind {
                    NodeKind::Application => application_at(language, &entry.address)
                        .map(application_value)
                        .unwrap_or_else(|_| "<unavailable>".to_owned()),
                    NodeKind::Case => case_at(language, &entry.address)
                        .map(case_header_value)
                        .unwrap_or_else(|| "<unavailable>".to_owned()),
                    _ => "<unavailable>".to_owned(),
                },
                Some(
                    AddressSegment::ApplicationCallee | AddressSegment::ApplicationArguments(_),
                ) => application_at(language, &entry.address)
                    .map(application_value)
                    .unwrap_or_else(|_| "<unavailable>".to_owned()),
                _ => "<unavailable>".to_owned(),
            }
        }
    }
}

pub(crate) fn constraint_value(constraint: &BinaryConstraint) -> String {
    format!(
        "Constraint(predicate={:?},left={:?},right={:?})",
        constraint.predicate, constraint.left, constraint.right
    )
}

pub(crate) fn case_header_value(case: &TypedCase) -> String {
    format!(
        "Case(selection={:?},expected={:?},scrutinee={:?},match_features={:?})",
        case.selection, case.expected, case.scrutinee, case.match_features
    )
}

pub(crate) fn case_branch_value(branch: &CaseBranch) -> String {
    let result = expression_structure_value(&branch.result);
    format!(
        "CaseBranch(condition={:?},belongs={:?},result={result})",
        branch.condition, branch.belongs
    )
}

pub(crate) fn expression_structure_value(expression: &Expression) -> String {
    match expression {
        Expression::SignApplication(_) => "node(Application)".to_owned(),
        Expression::PhonInterpolation(_) => "PhonInterpolation(node(Application))".to_owned(),
        Expression::Projection { value, dimension } => format!(
            "Projection({dimension:?},{})",
            expression_structure_value(value)
        ),
        Expression::Case(_) => "node(Case)".to_owned(),
        _ => expression_value(expression),
    }
}

pub(crate) fn application_value(application: &SignApplication) -> String {
    let arguments = application
        .arguments
        .iter()
        .map(|argument| {
            let value = match &argument.value {
                SignArgumentValue::SelfSign => "$self".to_owned(),
                SignArgumentValue::Slot(slot) => format!("slot({slot:?})"),
                SignArgumentValue::Application(_) => "node(Application)".to_owned(),
            };
            format!("{:?}={value}", argument.name)
        })
        .collect::<Vec<_>>()
        .join(",");
    // Keep historical named-call fingerprints byte-for-byte stable.
    let callee = match &application.callee {
        conlang_language::SignCallee::Named(name) => format!("{name:?}"),
        conlang_language::SignCallee::Value(SignArgumentValue::Application(_)) => {
            "node(Application)".to_owned()
        }
        value => format!("value({value})"),
    };
    format!("Application(callee={callee},arguments=[{arguments}])")
}

pub(crate) fn expression_value(expression: &Expression) -> String {
    match expression {
        Expression::SignApplication(application) => application_value(application),
        Expression::PhonInterpolation(application) => {
            format!("PhonInterpolation({})", application_value(application))
        }
        Expression::Projection { value, dimension } => {
            format!("Projection({dimension:?},{})", expression_value(value))
        }
        Expression::SignFragment(items) => format!("SignContext(items={})", items.len()),
        Expression::DimFragment { dim, items } => {
            format!("{}Context(items={})", dim.keyword(), items.len())
        }
        Expression::PhonTemplate(value) => format!("PhonTemplate({value:?})"),
        Expression::EnumValue(value) => format!("EnumValue({value:?})"),
        Expression::SelfSign => "$self".to_owned(),
        Expression::Slot(value) => format!("slot({value:?})"),
        Expression::ImplicitBase => "ImplicitBase".to_owned(),
        Expression::Case(case) => case_header_value(case),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_anchor_variants_are_distinct() {
        assert_ne!(Anchor::Start, Anchor::End);
    }
}
