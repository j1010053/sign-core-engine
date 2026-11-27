//! Identity-preserving rename and reference rewriting.
//! Debug: set `CONLANG_LOG=changeset::edit::references=debug` in the host.

use crate::edit::access::field_mismatch;
use crate::edit::access::SlotRenameScope;
use crate::edit::model::EditError;
use conlang_language::reference;
use conlang_language::{
    AddressSegment, Expression, Language, NodeEntryV1, SignApplication, SignArgumentValue, SignDef,
    SignItem, SlotMapOp, TypedCase,
};
use std::collections::BTreeSet;

pub(crate) fn slot_rename_scope(
    language: &Language,
    node: &NodeEntryV1,
    old: &str,
) -> Result<SlotRenameScope, EditError> {
    conlang_observability::trace_entry!("changeset::edit::references", "slot_rename_scope");
    let mut scope = SlotRenameScope {
        trait_indices: BTreeSet::new(),
        sign_indices: BTreeSet::new(),
        callee_names: BTreeSet::new(),
    };
    match node.address.0.as_slice() {
        [AddressSegment::Signs(sign), AddressSegment::Items(_)] => {
            scope.sign_indices.insert(*sign);
            scope
                .callee_names
                .insert(language.signs[*sign].name.clone());
        }
        [AddressSegment::Traits(trait_index), AddressSegment::Blocks(_), AddressSegment::Items(_)] =>
        {
            let target = language.traits[*trait_index].name.clone();
            let (registry, _) = conlang_language::ontology::OntologyRegistry::build(&[language]);
            for (index, trait_def) in language.traits.iter().enumerate() {
                let probe = SignDef {
                    exported: false,
                    id: conlang_language::SignId::synthetic(),
                    name: "__slot_rename_probe".to_owned(),
                    body: (vec![SignItem::TraitMount {
                        name: trait_def.name.clone(),
                        kind: conlang_language::TraitMountKind::Declaration,
                        args: vec![],
                    }])
                    .into(),
                };
                let inherited_owner = registry
                    .inheritance_order(&probe)
                    .iter()
                    .filter_map(|source| {
                        registry.node(&source.trait_name).and_then(|node| {
                            node.items
                                .iter()
                                .any(
                                    |item| matches!(item, SignItem::Slot(slot) if slot.name == old),
                                )
                                .then_some(source.trait_name.clone())
                        })
                    })
                    .next_back();
                // Rewrite only consumers whose effective slot is the node
                // being renamed.  A descendant may inherit through an
                // intermediate trait that shadows the same slot name; merely
                // checking its own body would incorrectly rewrite that
                // descendant's references to the shadowing declaration.
                if inherited_owner.as_deref() == Some(target.as_str()) {
                    scope.trait_indices.insert(index);
                }
            }
            for (index, sign) in language.signs.iter().enumerate() {
                let local_shadow = sign
                    .items
                    .iter()
                    .any(|item| matches!(item, SignItem::Slot(slot) if slot.name == old));
                let inheritance = registry.inheritance_order(sign);
                let inherited_owner = inheritance
                    .iter()
                    .filter_map(|source| {
                        registry.node(&source.trait_name).and_then(|node| {
                            node.items
                                .iter()
                                .any(
                                    |item| matches!(item, SignItem::Slot(slot) if slot.name == old),
                                )
                                .then_some(source.trait_name.clone())
                        })
                    })
                    .next_back();
                if !local_shadow && inherited_owner.as_deref() == Some(target.as_str()) {
                    scope.sign_indices.insert(index);
                    scope.callee_names.insert(sign.name.clone());
                }
            }
        }
        _ => return Err(field_mismatch(node, "slot owner")),
    }
    Ok(scope)
}

pub(crate) fn rewrite_slot_consumers(
    language: &mut Language,
    scope: &SlotRenameScope,
    old: &str,
    new: &str,
) {
    for index in &scope.trait_indices {
        for block in &mut language.traits[*index].blocks {
            rewrite_local_slot_refs_in_items(&mut block.items, old, new);
        }
    }
    for index in &scope.sign_indices {
        rewrite_local_slot_refs_in_items(&mut language.signs[*index].items, old, new);
    }
    let (registry, _) = conlang_language::ontology::OntologyRegistry::build(&[&*language]);
    let affected_traits = scope
        .trait_indices
        .iter()
        .map(|index| language.traits[*index].name.clone())
        .collect::<BTreeSet<_>>();
    let mut names = scope.callee_names.clone();
    for paradigm in &language.paradigms {
        if !paradigm.selector.branches.is_empty() && paradigm.selector.branches.iter().all(|branch| {
            matches!(&branch.result, Expression::SignApplication(call) if call.callee.named().is_some_and(|name| scope.callee_names.contains(name)))
        }) {
            names.insert(paradigm.name.clone());
        }
    }
    // A factory's own parameters and its returned Sign's parameters are
    // separate interfaces. Infer only statically known result owners.
    let mut returned_names = BTreeSet::new();
    for name in language
        .signs
        .iter()
        .map(|s| &s.name)
        .chain(language.paradigms.iter().map(|p| &p.name))
    {
        let Some(results) = returned_signs(language, &registry, name, &mut BTreeSet::new()) else {
            continue;
        };
        let affected = results
            .iter()
            .any(|result| scope.callee_names.contains(result));
        let unrelated = results.iter().any(|result| {
            !scope.callee_names.contains(result)
                && language.sign_named(result).is_some_and(|sign| {
                    conlang_language::construction::parameters_of(&registry.effective_sign(sign))
                        .iter()
                        .any(|p| p.name == old)
                })
        });
        if affected && !unrelated {
            returned_names.insert(format!("return:{name}"));
        }
    }
    names.extend(returned_names);
    let with_values = |sign: &SignDef, receives_slot: bool| {
        let mut targets = names.clone();
        if receives_slot {
            targets.insert("$self".to_owned());
        }
        for slot in conlang_language::construction::slots_of(&registry.effective_sign(sign)) {
            if slot
                .constraint
                .category()
                .is_some_and(|name| names.contains(name) || affected_traits.contains(name))
            {
                targets.insert(format!("$slot.{}", slot.name));
            }
        }
        targets
    };
    for (index, trait_def) in language.traits.iter_mut().enumerate() {
        let probe = SignDef {
            exported: false,
            id: conlang_language::SignId::synthetic(),
            name: "__rename_probe".into(),
            body: vec![SignItem::TraitMount {
                name: trait_def.name.clone(),
                kind: conlang_language::TraitMountKind::Declaration,
                args: vec![],
            }]
            .into(),
        };
        let targets = with_values(&probe, scope.trait_indices.contains(&index));
        for block in &mut trait_def.blocks {
            rewrite_application_parameters_in_items(&mut block.items, &targets, old, new);
        }
    }
    for (index, sign) in language.signs.iter_mut().enumerate() {
        let targets = with_values(sign, scope.sign_indices.contains(&index));
        rewrite_application_parameters_in_items(&mut sign.items, &targets, old, new);
    }
    for paradigm in &mut language.paradigms {
        for branch in &mut paradigm.selector.branches {
            rewrite_application_parameters_in_expression(&mut branch.result, &names, old, new);
        }
    }
}

fn returned_signs(
    language: &Language,
    registry: &conlang_language::ontology::OntologyRegistry,
    name: &str,
    visiting: &mut BTreeSet<String>,
) -> Option<BTreeSet<String>> {
    fn expression(
        language: &Language,
        registry: &conlang_language::ontology::OntologyRegistry,
        value: &Expression,
        owner: &str,
        visiting: &mut BTreeSet<String>,
    ) -> Option<BTreeSet<String>> {
        match value {
            Expression::SelfSign | Expression::ImplicitBase => {
                Some(BTreeSet::from([owner.to_owned()]))
            }
            Expression::SignApplication(call) => {
                returned_signs(language, registry, call.callee.named()?, visiting)
            }
            Expression::Case(case) => {
                let mut result = BTreeSet::new();
                if !case
                    .branches
                    .iter()
                    .any(|b| b.condition == conlang_language::CaseCondition::Base)
                {
                    result.insert(owner.to_owned());
                }
                for branch in &case.branches {
                    result.extend(expression(
                        language,
                        registry,
                        &branch.result,
                        owner,
                        visiting,
                    )?);
                }
                Some(result)
            }
            // Dynamic fragments can change the interface. Do not guess an
            // argument owner from the factory's spelling in that situation.
            _ => None,
        }
    }
    if !visiting.insert(name.to_owned()) {
        return None;
    }
    let result = (|| {
        if let Some(paradigm) = language.paradigm_named(name) {
            let mut result = BTreeSet::new();
            for branch in &paradigm.selector.branches {
                result.extend(expression(
                    language,
                    registry,
                    &branch.result,
                    name,
                    visiting,
                )?);
            }
            return Some(result);
        }
        let sign = registry.effective_sign(language.sign_named(name)?);
        let mut owners = BTreeSet::from([name.to_owned()]);
        for item in &sign.items {
            if let SignItem::SignExpression(value) = item {
                let mut next = BTreeSet::new();
                for owner in &owners {
                    next.extend(expression(
                        language,
                        registry,
                        &value.expression,
                        owner,
                        visiting,
                    )?);
                }
                owners = next;
            }
        }
        Some(owners)
    })();
    visiting.remove(name);
    result
}

pub(crate) fn rewrite_local_slot_refs_in_items(items: &mut [SignItem], old: &str, new: &str) {
    for item in items {
        match item {
            // 義項/衍生邊與 `pass` 不持 slot 引用。
            SignItem::Pass
            | SignItem::Slot(_)
            | SignItem::FeatureDecl(_)
            | SignItem::FeatureValue(_)
            | SignItem::Sense(_)
            | SignItem::SenseEdge(_) => {}
            SignItem::SlotFeatureBinding(binding) => {
                if binding.slot == old {
                    binding.slot = new.to_owned();
                }
                binding.value = reference::rename_slot(&binding.value, old, new);
            }
            SignItem::SlotMap(SlotMapOp::AutoFillCall { slot, filler }) => {
                if slot == old {
                    *slot = new.to_owned();
                }
                rewrite_local_slot_refs_in_application(filler, old, new);
            }
            SignItem::SlotMap(operation) => match operation {
                SlotMapOp::Preserve { slot }
                | SlotMapOp::Rename { slot, .. }
                | SlotMapOp::AutoFill { slot, .. }
                | SlotMapOp::Internalize { slot }
                | SlotMapOp::Optional { slot, .. }
                    if slot == old =>
                {
                    *slot = new.to_owned();
                }
                _ => {}
            },
            SignItem::RoleBinding(binding) if binding.slot == old => {
                binding.slot = new.to_owned();
            }
            SignItem::Constraint(constraint) => {
                constraint.left = reference::rename_slot(&constraint.left, old, new);
                constraint.right = reference::rename_slot(&constraint.right, old, new);
            }
            SignItem::Rule(rule) | SignItem::FeatureRule(rule) => {
                rule.body = reference::rename_slot(&rule.body, old, new);
                for branch in &mut rule.else_chain {
                    *branch = reference::rename_slot(branch, old, new);
                }
                for branch in &mut rule.then_chain {
                    *branch = reference::rename_slot(branch, old, new);
                }
            }
            SignItem::Def(def) => {
                def.value = reference::rename_slot(&def.value, old, new);
            }
            SignItem::PhonPart(part) => {
                if let Some(template) = &mut part.template {
                    *template = reference::rename_slot(template, old, new);
                }
            }
            SignItem::Realization(realization) => {
                // Typed realization case slot-renames flow through the shared
                // case-expression rewrite; the former flat branches are gone.
                rewrite_local_slot_refs_in_case(&mut realization.expression, old, new);
            }
            SignItem::SignExpression(expression) => {
                rewrite_local_slot_refs_in_expression(&mut expression.expression, old, new)
            }
            SignItem::FeatureExpression(expression) => {
                rewrite_local_slot_refs_in_expression(&mut expression.expression, old, new)
            }
            SignItem::RoleExpression(expression) => {
                rewrite_local_slot_refs_in_expression(&mut expression.expression, old, new)
            }
            SignItem::TraitMount {
                kind:
                    conlang_language::TraitMountKind::Whole | conlang_language::TraitMountKind::Block(_),
                ..
            }
            | SignItem::TraitMount {
                name: _,
                kind: conlang_language::TraitMountKind::Declaration,
                ..
            }
            | SignItem::RoleDecl(_)
            | SignItem::RoleBinding(_) => {}
        }
    }
}

pub(crate) fn rewrite_local_slot_refs_in_case(case: &mut TypedCase, old: &str, new: &str) {
    if let Some(scrutinee) = &mut case.scrutinee {
        *scrutinee = reference::rename_slot(scrutinee, old, new);
    }
    for branch in &mut case.branches {
        if let conlang_language::CaseCondition::Guard(guard) = &mut branch.condition {
            *guard = reference::rename_slot(guard, old, new);
        }
        rewrite_local_slot_refs_in_expression(&mut branch.result, old, new);
    }
}

pub(crate) fn rewrite_local_slot_refs_in_expression(
    expression: &mut Expression,
    old: &str,
    new: &str,
) {
    match expression {
        Expression::SignApplication(application) | Expression::PhonInterpolation(application) => {
            rewrite_local_slot_refs_in_application(application, old, new)
        }
        Expression::Projection { value, .. } => {
            rewrite_local_slot_refs_in_expression(value, old, new)
        }
        Expression::SignFragment(items) | Expression::DimFragment { items, .. } => {
            rewrite_local_slot_refs_in_items(items, old, new)
        }
        Expression::PhonTemplate(template) => {
            *template = reference::rename_slot(template, old, new)
        }
        Expression::Slot(slot) if slot == old => *slot = new.to_owned(),
        Expression::Case(case) => rewrite_local_slot_refs_in_case(case, old, new),
        Expression::EnumValue(_)
        | Expression::SelfSign
        | Expression::Slot(_)
        | Expression::ImplicitBase => {}
    }
}

pub(crate) fn rewrite_local_slot_refs_in_application(
    application: &mut SignApplication,
    old: &str,
    new: &str,
) {
    match &mut application.callee {
        conlang_language::SignCallee::Value(SignArgumentValue::Slot(slot)) if slot == old => {
            *slot = new.to_owned()
        }
        conlang_language::SignCallee::Value(SignArgumentValue::Application(call)) => {
            rewrite_local_slot_refs_in_application(call, old, new)
        }
        _ => {}
    }
    for argument in &mut application.arguments {
        match &mut argument.value {
            SignArgumentValue::Slot(slot) if slot == old => *slot = new.to_owned(),
            SignArgumentValue::Application(nested) => {
                rewrite_local_slot_refs_in_application(nested, old, new)
            }
            SignArgumentValue::SelfSign | SignArgumentValue::Slot(_) => {}
        }
    }
}

pub(crate) fn rewrite_application_parameters_in_items(
    items: &mut [SignItem],
    callees: &BTreeSet<String>,
    old: &str,
    new: &str,
) {
    for item in items {
        match item {
            SignItem::SlotMap(SlotMapOp::AutoFillCall { filler, .. }) => {
                rewrite_application_parameters(filler, callees, old, new)
            }
            SignItem::SignExpression(expression) => rewrite_application_parameters_in_expression(
                &mut expression.expression,
                callees,
                old,
                new,
            ),
            SignItem::FeatureExpression(expression) => {
                rewrite_application_parameters_in_expression(
                    &mut expression.expression,
                    callees,
                    old,
                    new,
                )
            }
            SignItem::RoleExpression(expression) => rewrite_application_parameters_in_expression(
                &mut expression.expression,
                callees,
                old,
                new,
            ),
            SignItem::Realization(realization) => {
                let case = &mut realization.expression;
                for branch in &mut case.branches {
                    rewrite_application_parameters_in_expression(
                        &mut branch.result,
                        callees,
                        old,
                        new,
                    );
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn rewrite_application_parameters_in_expression(
    expression: &mut Expression,
    callees: &BTreeSet<String>,
    old: &str,
    new: &str,
) {
    match expression {
        Expression::SignApplication(application) | Expression::PhonInterpolation(application) => {
            rewrite_application_parameters(application, callees, old, new)
        }
        Expression::Projection { value, .. } => {
            rewrite_application_parameters_in_expression(value, callees, old, new)
        }
        Expression::SignFragment(items) | Expression::DimFragment { items, .. } => {
            rewrite_application_parameters_in_items(items, callees, old, new)
        }
        Expression::Case(case) => {
            for branch in &mut case.branches {
                rewrite_application_parameters_in_expression(&mut branch.result, callees, old, new);
            }
        }
        Expression::PhonTemplate(_)
        | Expression::EnumValue(_)
        | Expression::SelfSign
        | Expression::Slot(_)
        | Expression::ImplicitBase => {}
    }
}

pub(crate) fn rewrite_application_parameters(
    application: &mut SignApplication,
    callees: &BTreeSet<String>,
    old: &str,
    new: &str,
) {
    fn source_origin(call: &SignApplication) -> String {
        match &call.callee {
            conlang_language::SignCallee::Value(SignArgumentValue::Application(inner)) => {
                source_origin(inner)
            }
            other => other.to_string(),
        }
    }
    let target = match application.callee.application() {
        Some(inner) => format!("return:{}", source_origin(inner)),
        None => application.callee.to_string(),
    };
    if callees.contains(&target) {
        for argument in &mut application.arguments {
            if argument.name.as_deref() == Some(old) {
                argument.name = Some(new.to_owned());
            }
        }
    }
    if let Some(nested) = application.callee.application_mut() {
        rewrite_application_parameters(nested, callees, old, new);
    }
    for argument in &mut application.arguments {
        if let SignArgumentValue::Application(nested) = &mut argument.value {
            rewrite_application_parameters(nested, callees, old, new);
        }
    }
}

pub(crate) fn rewrite_sign_refs(language: &mut Language, old: &str, new: &str) {
    for sign in &mut language.signs {
        rewrite_sign_refs_in_items(&mut sign.items, old, new);
    }
    for trait_def in &mut language.traits {
        for block in &mut trait_def.blocks {
            rewrite_sign_refs_in_items(&mut block.items, old, new);
        }
    }
    for paradigm in &mut language.paradigms {
        rewrite_sign_refs_in_case(&mut paradigm.selector, old, new);
    }
}

pub(crate) fn rewrite_sign_refs_in_items(items: &mut [SignItem], old: &str, new: &str) {
    for item in items {
        match item {
            SignItem::SlotMap(SlotMapOp::AutoFill { filler, .. }) if filler == old => {
                *filler = new.to_owned()
            }
            SignItem::SlotMap(SlotMapOp::AutoFillCall { filler, .. }) => {
                rewrite_sign_refs_in_application(filler, old, new)
            }
            SignItem::Def(def) if def.path == "origin" && def.value == format!("sign({old})") => {
                def.value = format!("sign({new})")
            }
            SignItem::SignExpression(expression) => {
                rewrite_sign_refs_in_expression(&mut expression.expression, old, new)
            }
            SignItem::FeatureExpression(expression) => {
                rewrite_sign_refs_in_expression(&mut expression.expression, old, new)
            }
            SignItem::RoleExpression(expression) => {
                rewrite_sign_refs_in_expression(&mut expression.expression, old, new)
            }
            SignItem::Realization(realization) => {
                let case = &mut realization.expression;
                rewrite_sign_refs_in_case(case, old, new);
            }
            _ => {}
        }
    }
}

pub(crate) fn rewrite_sign_refs_in_expression(expression: &mut Expression, old: &str, new: &str) {
    match expression {
        Expression::SignApplication(application) | Expression::PhonInterpolation(application) => {
            rewrite_sign_refs_in_application(application, old, new)
        }
        Expression::Projection { value, .. } => rewrite_sign_refs_in_expression(value, old, new),
        Expression::Case(case) => rewrite_sign_refs_in_case(case, old, new),
        _ => {}
    }
}

pub(crate) fn rewrite_sign_refs_in_application(
    application: &mut SignApplication,
    old: &str,
    new: &str,
) {
    if application.callee.named() == Some(old) {
        application.callee = new.to_owned().into();
    }
    if let Some(nested) = application.callee.application_mut() {
        rewrite_sign_refs_in_application(nested, old, new);
    }
    for argument in &mut application.arguments {
        if let SignArgumentValue::Application(nested) = &mut argument.value {
            rewrite_sign_refs_in_application(nested, old, new);
        }
    }
}

pub(crate) fn rewrite_sign_refs_in_case(case: &mut TypedCase, old: &str, new: &str) {
    for branch in &mut case.branches {
        rewrite_sign_refs_in_expression(&mut branch.result, old, new);
    }
}
