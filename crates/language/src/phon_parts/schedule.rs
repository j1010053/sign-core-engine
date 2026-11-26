//! Delay scalar computations that read a context-dependent part occurrence.
use super::*;
use crate::{CaseCondition, Dim, Expression, TypedCase};
use std::collections::BTreeSet;

#[derive(Default)]
struct Reads { slots: BTreeSet<String>, fields: BTreeSet<String> }

fn text_reads(text: &str, dim: Dim, reads: &mut Reads) {
    for token in text.split(|ch: char| !(ch.is_alphanumeric() || matches!(ch, '$' | '.' | '_' | '-'))) {
        if let Some(slot) = token.strip_prefix("$slot.") {
            reads.slots.insert(slot.split('.').next().unwrap_or(slot).into());
        } else if let Some(field) = token.strip_prefix("$self.") {
            reads.fields.insert(field.into());
        } else if token.contains('.') {
            reads.fields.insert(token.into());
        } else if !token.is_empty() {
            reads.fields.insert(format!("{}.{}", dim.keyword(), token));
        }
    }
}

fn case_reads(case: &TypedCase, condition: Option<&CaseCondition>, dim: Dim, reads: &mut Reads) {
    if let Some(scrutinee) = &case.scrutinee { text_reads(scrutinee, dim, reads); }
    for field in &case.match_features { reads.fields.insert(field.clone()); }
    let conditions: Vec<_> = condition.map(|value| vec![value]).unwrap_or_else(|| case.branches.iter().map(|branch| &branch.condition).collect());
    for condition in conditions {
        if let CaseCondition::Guard(guard) = condition { text_reads(guard, dim, reads); }
    }
}

fn expression_reads(value: &Expression, dim: Dim, reads: &mut Reads) {
    match value {
        Expression::Case(case) => {
            case_reads(case, None, dim, reads);
            for branch in &case.branches { expression_reads(&branch.result, dim, reads); }
        }
        Expression::Slot(slot) => { reads.slots.insert(slot.clone()); },
        Expression::Projection { value, .. } => expression_reads(value, dim, reads),
        _ => {},
    }
}

fn dependencies(item: &SignItem) -> (Reads, BTreeSet<String>) {
    let mut reads = Reads::default();
    let mut writes = BTreeSet::new();
    match item {
        SignItem::Rule(rule) | SignItem::FeatureRule(rule) if rule.dim != Dim::Phon => {
            for branch in std::iter::once(&rule.body).chain(&rule.else_chain).chain(&rule.then_chain) {
                if let Some((field, rhs)) = branch.split_once("=>") {
                    writes.insert(format!("{}.{}", rule.dim.keyword(), field.trim()));
                    text_reads(rhs, rule.dim, &mut reads);
                }
            }
        }
        SignItem::FeatureExpression(value) => {
            writes.insert(format!("{}.{}", value.dim.keyword(), value.name));
            expression_reads(&value.expression, value.dim, &mut reads);
        }
        SignItem::RoleExpression(value) => {
            writes.insert(format!("sem.role.{}", value.name));
            expression_reads(&value.expression, Dim::Sem, &mut reads);
        }
        _ => {},
    }
    (reads, writes)
}

pub(crate) fn pending_slots(token: &DerivedToken) -> BTreeSet<String> {
    token.bound_fillers().iter().filter_map(|(slot, filler)| {
        let pending = match filler {
            BoundFiller::Owned { committed, .. } => has_parts(committed),
            BoundFiller::Derived(child) => child.resolved_form.is_none() && needs_material(&child.rule_sign),
        };
        pending.then(|| slot.clone())
    }).collect()
}

pub(crate) fn deferred_items(token: &DerivedToken) -> (BTreeSet<usize>, BTreeSet<String>) {
    let pending = pending_slots(token);
    let mut indices = BTreeSet::new();
    let mut fields = BTreeSet::new();
    if pending.is_empty() { return (indices, fields); }
    loop {
        let before = indices.len();
        for (index, item) in token.rule_sign.items.iter().enumerate() {
            let (reads, writes) = dependencies(item);
            if !reads.slots.is_disjoint(&pending) || !reads.fields.is_disjoint(&fields) {
                indices.insert(index); fields.extend(writes);
            }
        }
        if indices.len() == before { break; }
    }
    for (index, item) in token.rule_sign.items.iter().enumerate() {
        if let SignItem::RoleDecl(role) = item {
            if fields.contains(&format!("sem.role.{}", role.name)) { indices.insert(index); }
        }
    }
    (indices, fields)
}

pub(crate) fn check_case(token: &DerivedToken, case: &TypedCase, condition: &CaseCondition) -> Result<(), PhonPartError> {
    let pending = pending_slots(token);
    if pending.is_empty() { return Ok(()); }
    let (_, fields) = deferred_items(token);
    let mut reads = Reads::default();
    case_reads(case, Some(condition), Dim::Syn, &mut reads);
    if !reads.slots.is_disjoint(&pending) || !reads.fields.is_disjoint(&fields) {
        return Err(PhonPartError::new("PHON_PART_CONTEXT_CYCLE", format!("{}.case -> {:?} -> {}.case (occurrence context is not committed)", token.construction, pending, token.construction)));
    }
    Ok(())
}
