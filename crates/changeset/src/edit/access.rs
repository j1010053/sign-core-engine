//! Typed source-node navigation.
//! Debug: set `CONLANG_LOG=changeset::edit::access=debug` in the host.

use crate::edit::model::{expression_node_kind, item_kind, EditError};
use conlang_language::{
    AddressSegment, CaseBranch, Def, Dim, Expression, Language, NodeAddress, NodeEntryV1, NodeKind,
    PhonBlock, Rule, SignApplication, SignArgumentValue, SignDef, SignItem, Slot, TraitDef,
    TypedCase,
};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListKey {
    Dsl,
    Distribution,
    Traits,
    Paradigms,
    Signs,
    Blocks,
    Items,
    RuleElse,
    RuleThen,
    PhonLeaf,
    PhonThen,
    PhonElse,
    CaseBranches,
}

pub(crate) fn segment(key: ListKey, index: usize) -> AddressSegment {
    match key {
        ListKey::Dsl => AddressSegment::DslDeclarations(index),
        ListKey::Distribution => AddressSegment::Distribution(index),
        ListKey::Traits => AddressSegment::Traits(index),
        ListKey::Paradigms => AddressSegment::Paradigms(index),
        ListKey::Signs => AddressSegment::Signs(index),
        ListKey::Blocks => AddressSegment::Blocks(index),
        ListKey::Items => AddressSegment::Items(index),
        ListKey::RuleElse => AddressSegment::RuleElse(index),
        ListKey::RuleThen => AddressSegment::RuleThen(index),
        ListKey::PhonLeaf => AddressSegment::PhonLeaf(index),
        ListKey::PhonThen => AddressSegment::PhonThen(index),
        ListKey::PhonElse => AddressSegment::PhonElse(index),
        ListKey::CaseBranches => AddressSegment::CaseBranches(index),
    }
}

pub(crate) fn segment_index(value: &AddressSegment, key: ListKey) -> Option<usize> {
    match (key, value) {
        (ListKey::Dsl, AddressSegment::DslDeclarations(index))
        | (ListKey::Distribution, AddressSegment::Distribution(index))
        | (ListKey::Traits, AddressSegment::Traits(index))
        | (ListKey::Paradigms, AddressSegment::Paradigms(index))
        | (ListKey::Signs, AddressSegment::Signs(index))
        | (ListKey::Blocks, AddressSegment::Blocks(index))
        | (ListKey::Items, AddressSegment::Items(index))
        | (ListKey::RuleElse, AddressSegment::RuleElse(index))
        | (ListKey::RuleThen, AddressSegment::RuleThen(index))
        | (ListKey::PhonLeaf, AddressSegment::PhonLeaf(index))
        | (ListKey::PhonThen, AddressSegment::PhonThen(index))
        | (ListKey::PhonElse, AddressSegment::PhonElse(index)) => Some(*index),
        (ListKey::CaseBranches, AddressSegment::CaseBranches(index)) => Some(*index),
        _ => None,
    }
}

pub(crate) fn address_list_position(address: &NodeAddress) -> Result<(ListKey, usize), EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "address_list_position");
    let segment = address.0.last().ok_or(EditError::RootImmutable)?;
    let result = match segment {
        AddressSegment::DslDeclarations(index) => (ListKey::Dsl, *index),
        AddressSegment::Distribution(index) => (ListKey::Distribution, *index),
        AddressSegment::Traits(index) => (ListKey::Traits, *index),
        AddressSegment::Paradigms(index) => (ListKey::Paradigms, *index),
        AddressSegment::Signs(index) => (ListKey::Signs, *index),
        AddressSegment::Blocks(index) => (ListKey::Blocks, *index),
        AddressSegment::Items(index) => (ListKey::Items, *index),
        AddressSegment::RuleElse(index) => (ListKey::RuleElse, *index),
        AddressSegment::RuleThen(index) => (ListKey::RuleThen, *index),
        AddressSegment::PhonLeaf(index) => (ListKey::PhonLeaf, *index),
        AddressSegment::PhonThen(index) => (ListKey::PhonThen, *index),
        AddressSegment::PhonElse(index) => (ListKey::PhonElse, *index),
        AddressSegment::CaseBranches(index) => (ListKey::CaseBranches, *index),
        AddressSegment::CaseExpression
        | AddressSegment::CaseResult
        | AddressSegment::ApplicationCallee
        | AddressSegment::ApplicationArguments(_) => {
            return Err(EditError::FieldMismatch(
                "node is not an editable semantic sequence element".to_owned(),
            ))
        }
    };
    Ok(result)
}

pub(crate) fn is_item_kind(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::TraitUse
            | NodeKind::Belongs
            | NodeKind::Slot
            | NodeKind::SlotMap
            | NodeKind::FeatureDeclaration
            | NodeKind::FeatureValue
            | NodeKind::SlotFeatureBinding
            | NodeKind::RoleDeclaration
            | NodeKind::RoleBinding
            | NodeKind::PhonPart
            | NodeKind::Sense
            | NodeKind::SenseEdge
            | NodeKind::Case
            | NodeKind::Constraint
            | NodeKind::FeatureRule
            | NodeKind::Definition
            | NodeKind::Rule
    )
}

pub(crate) fn def_dimension(path: &str) -> Option<Dim> {
    let head = path.split_once('.').map(|(head, _)| head).unwrap_or(path);
    Dim::parse(head)
}

pub(crate) fn dim_base(dim: Dim) -> u16 {
    match dim {
        Dim::Syn => 10,
        Dim::Phon => 20,
        Dim::Sem => 30,
        Dim::Prag => 40,
    }
}

pub(crate) fn item_group(item: &SignItem) -> u16 {
    conlang_observability::trace_entry!("changeset::edit::access", "item_group");
    match item {
        // `pass` 與內容互斥(驗證擋),故與 `belongs` 同組不會造成排序歧義
        SignItem::Pass => 0,
        SignItem::TraitMount {
            name: _,
            kind: conlang_language::TraitMountKind::Declaration,
            ..
        } => 0,
        SignItem::TraitMount {
            kind:
                conlang_language::TraitMountKind::Whole | conlang_language::TraitMountKind::Block(_),
            ..
        } => 1,
        SignItem::Def(def) if def_dimension(&def.path).is_none() => 2,
        SignItem::Slot(_) => dim_base(Dim::Syn),
        SignItem::SlotFeatureBinding(_) => dim_base(Dim::Syn) + 1,
        SignItem::FeatureDecl(value) => dim_base(value.dim) + 2,
        SignItem::FeatureValue(value) => dim_base(value.dim) + 2,
        SignItem::FeatureExpression(value) => dim_base(value.dim) + 2,
        SignItem::FeatureRule(rule) => dim_base(rule.dim) + 2,
        SignItem::RoleDecl(_) | SignItem::RoleBinding(_) | SignItem::RoleExpression(_) => {
            dim_base(Dim::Sem) + 3
        }
        // 義項先於衍生邊(邊引用義項),兩者都在 sem 區段。
        SignItem::Sense(_) => dim_base(Dim::Sem) + 1,
        SignItem::SenseEdge(_) => dim_base(Dim::Sem) + 2,
        SignItem::Realization(_) => dim_base(Dim::Phon) + 3,
        SignItem::PhonPart(_) => dim_base(Dim::Phon) + 2,
        SignItem::Def(def) => dim_base(def_dimension(&def.path).unwrap_or(Dim::Syn)) + 4,
        SignItem::Rule(rule) => dim_base(rule.dim) + 4,
        SignItem::SlotMap(_) => dim_base(Dim::Syn) + 4,
        SignItem::Constraint(_) => 50,
        SignItem::SignExpression(_) => 51,
    }
}

pub(crate) fn kind_at(language: &Language, address: &NodeAddress) -> Option<NodeKind> {
    let (language, local_address) = language.scope_at_address(&address.0)?;
    let address = &NodeAddress(local_address.to_vec());

    if let Some(item) = item_at_address(language, address) {
        return Some(item_kind(item));
    }
    match address.0.as_slice() {
        [] => Some(NodeKind::Language),
        [AddressSegment::DslDeclarations(index)] if *index < language.dsl_decls.len() => {
            Some(NodeKind::DslDeclaration)
        }
        [AddressSegment::Distribution(index)] if *index < language.distribution.len() => {
            Some(NodeKind::Distribution)
        }
        [AddressSegment::Traits(index)] if *index < language.traits.len() => Some(NodeKind::Trait),
        [AddressSegment::Paradigms(index)] if *index < language.paradigms.len() => {
            Some(NodeKind::Paradigm)
        }
        [AddressSegment::Paradigms(index), AddressSegment::CaseExpression]
            if *index < language.paradigms.len() =>
        {
            Some(NodeKind::Case)
        }
        [AddressSegment::Signs(index)] if *index < language.signs.len() => Some(NodeKind::Sign),
        [AddressSegment::Traits(trait_index), AddressSegment::Blocks(block)]
            if language
                .traits
                .get(*trait_index)?
                .blocks
                .get(*block)
                .is_some() =>
        {
            Some(NodeKind::Block)
        }
        path => {
            let parent = NodeAddress(path[..path.len().checked_sub(1)?].to_vec());
            match path.last()? {
                AddressSegment::RuleElse(index)
                    if *index < rule_at(language, &parent).ok()?.else_chain.len() =>
                {
                    Some(NodeKind::RuleElseBranch)
                }
                AddressSegment::RuleThen(index)
                    if *index < rule_at(language, &parent).ok()?.then_chain.len() =>
                {
                    Some(NodeKind::RuleThenBranch)
                }
                AddressSegment::PhonLeaf(index) => {
                    match phon_container_block(language, &parent).ok()? {
                        PhonBlock::Leaf(statements) if *index < statements.len() => {
                            Some(NodeKind::PhonStatement)
                        }
                        _ => None,
                    }
                }
                AddressSegment::PhonThen(index) => {
                    match phon_container_block(language, &parent).ok()? {
                        PhonBlock::Then(elements) if *index < elements.len() => {
                            Some(NodeKind::PhonBlockNode)
                        }
                        _ => None,
                    }
                }
                AddressSegment::PhonElse(index) => {
                    match phon_container_block(language, &parent).ok()? {
                        PhonBlock::Else(elements) if *index < elements.len() => {
                            Some(NodeKind::PhonBlockNode)
                        }
                        _ => None,
                    }
                }
                AddressSegment::CaseBranches(index) => {
                    let case_parent = NodeAddress(path[..path.len() - 1].to_vec());
                    let case = case_at(language, &case_parent)?;
                    (*index < case.branches.len()).then_some(NodeKind::CaseBranch)
                }
                AddressSegment::CaseResult => {
                    let branch_parent = NodeAddress(path[..path.len() - 1].to_vec());
                    case_branch_at(language, &branch_parent)
                        .ok()
                        .and_then(|branch| expression_node_kind(&branch.result))
                }
                AddressSegment::ApplicationCallee => application_at(language, &parent)
                    .ok()
                    .and_then(|call| call.callee.application())
                    .map(|_| NodeKind::Application),
                AddressSegment::ApplicationArguments(index) => {
                    let application_parent = NodeAddress(path[..path.len() - 1].to_vec());
                    application_at(language, &application_parent)
                        .ok()
                        .and_then(|application| application.arguments.get(*index))
                        .and_then(|argument| match argument.value {
                            SignArgumentValue::Application(_) => Some(NodeKind::Application),
                            _ => None,
                        })
                }
                _ => None,
            }
        }
    }
}

pub(crate) fn case_at<'a>(
    language: &'a Language,
    address: &NodeAddress,
) -> Option<&'a conlang_language::TypedCase> {
    let (language, local_address) = language.scope_at_address(&address.0)?;
    let address = &NodeAddress(local_address.to_vec());

    if let [AddressSegment::Paradigms(index), AddressSegment::CaseExpression, tail @ ..] =
        address.0.as_slice()
    {
        return case_at_tail(&language.paradigms.get(*index)?.selector, tail);
    }
    let (item_address, tail) = split_item_address(address)?;
    let item = item_at_address(language, &item_address)?;
    let (case, tail) = root_case(item, tail)?;
    case_at_tail(case, tail)
}

pub(crate) fn case_at_mut<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Result<&'a mut TypedCase, EditError> {
    let (language, local_address) = language
        .scope_at_address_mut(&address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let address = &NodeAddress(local_address.to_vec());

    conlang_observability::trace_entry!("changeset::edit::access", "case_at_mut");
    if let [AddressSegment::Paradigms(index), AddressSegment::CaseExpression, tail @ ..] =
        address.0.as_slice()
    {
        let selector = &mut language
            .paradigms
            .get_mut(*index)
            .ok_or_else(|| EditError::FieldMismatch("paradigm address is stale".to_owned()))?
            .selector;
        return case_at_tail_mut(selector, tail)
            .ok_or_else(|| EditError::FieldMismatch("case address is stale".to_owned()));
    }
    let (item_address, tail) = split_item_address(address)
        .ok_or_else(|| EditError::FieldMismatch("expected case address".to_owned()))?;
    let item = item_at_address_mut(language, &item_address)?;
    let (case, tail) = root_case_mut(item, tail)
        .ok_or_else(|| EditError::FieldMismatch("expected case address".to_owned()))?;
    case_at_tail_mut(case, tail)
        .ok_or_else(|| EditError::FieldMismatch("case address is stale".to_owned()))
}

pub(crate) fn case_branch_at<'a>(
    language: &'a Language,
    address: &NodeAddress,
) -> Result<&'a CaseBranch, EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "case_branch_at");
    let parent = address.parent().ok_or(EditError::RootImmutable)?;
    let Some(AddressSegment::CaseBranches(index)) = address.0.last() else {
        return Err(EditError::FieldMismatch(
            "expected case branch address".to_owned(),
        ));
    };
    case_at(language, &parent)
        .and_then(|case| case.branches.get(*index))
        .ok_or_else(|| EditError::FieldMismatch("case branch address is stale".to_owned()))
}

pub(crate) fn case_branch_at_mut<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Result<&'a mut CaseBranch, EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "case_branch_at_mut");
    let parent = address.parent().ok_or(EditError::RootImmutable)?;
    let Some(AddressSegment::CaseBranches(index)) = address.0.last() else {
        return Err(EditError::FieldMismatch(
            "expected case branch address".to_owned(),
        ));
    };
    case_at_mut(language, &parent)?
        .branches
        .get_mut(*index)
        .ok_or_else(|| EditError::FieldMismatch("case branch address is stale".to_owned()))
}

pub(crate) fn application_at<'a>(
    language: &'a Language,
    address: &NodeAddress,
) -> Result<&'a SignApplication, EditError> {
    let (language, local_address) = language
        .scope_at_address(&address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let address = &NodeAddress(local_address.to_vec());

    conlang_observability::trace_entry!("changeset::edit::access", "application_at");
    if let [AddressSegment::Paradigms(index), AddressSegment::CaseExpression, tail @ ..] =
        address.0.as_slice()
    {
        let selector = &language
            .paradigms
            .get(*index)
            .ok_or_else(|| EditError::FieldMismatch("paradigm address is stale".to_owned()))?
            .selector;
        return application_at_case_tail(selector, tail).ok_or_else(|| {
            EditError::FieldMismatch("paradigm application address is stale".to_owned())
        });
    }
    let (item_address, tail) = split_item_address(address)
        .ok_or_else(|| EditError::FieldMismatch("expected application address".to_owned()))?;
    let item = item_at_address(language, &item_address)
        .ok_or_else(|| EditError::FieldMismatch("application item is stale".to_owned()))?;
    if let Some(application) = root_application(item, tail) {
        return Ok(application);
    }
    let (case, tail) = root_case(item, tail)
        .ok_or_else(|| EditError::FieldMismatch("expected application address".to_owned()))?;
    application_at_case_tail(case, tail)
        .ok_or_else(|| EditError::FieldMismatch("application address is stale".to_owned()))
}

pub(crate) fn application_at_mut<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Result<&'a mut SignApplication, EditError> {
    let (language, local_address) = language
        .scope_at_address_mut(&address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let address = &NodeAddress(local_address.to_vec());

    conlang_observability::trace_entry!("changeset::edit::access", "application_at_mut");
    if let [AddressSegment::Paradigms(index), AddressSegment::CaseExpression, tail @ ..] =
        address.0.as_slice()
    {
        let selector = &mut language
            .paradigms
            .get_mut(*index)
            .ok_or_else(|| EditError::FieldMismatch("paradigm address is stale".to_owned()))?
            .selector;
        return application_at_case_tail_mut(selector, tail).ok_or_else(|| {
            EditError::FieldMismatch("paradigm application address is stale".to_owned())
        });
    }
    let (item_address, tail) = split_item_address(address)
        .ok_or_else(|| EditError::FieldMismatch("expected application address".to_owned()))?;
    let item = item_at_address_mut(language, &item_address)?;
    match item {
        SignItem::SignExpression(expression) => {
            return application_at_expression_tail_mut(&mut expression.expression, tail)
                .ok_or_else(|| {
                    EditError::FieldMismatch("application address is stale".to_owned())
                });
        }
        SignItem::FeatureExpression(expression) => {
            return application_at_expression_tail_mut(&mut expression.expression, tail)
                .ok_or_else(|| {
                    EditError::FieldMismatch("application address is stale".to_owned())
                });
        }
        SignItem::RoleExpression(expression) => {
            return application_at_expression_tail_mut(&mut expression.expression, tail)
                .ok_or_else(|| {
                    EditError::FieldMismatch("application address is stale".to_owned())
                });
        }
        _ => {}
    }
    let (case, tail) = root_case_mut(item, tail)
        .ok_or_else(|| EditError::FieldMismatch("expected application address".to_owned()))?;
    application_at_case_tail_mut(case, tail)
        .ok_or_else(|| EditError::FieldMismatch("application address is stale".to_owned()))
}

pub(crate) fn root_application<'a>(
    item: &'a SignItem,
    tail: &[AddressSegment],
) -> Option<&'a SignApplication> {
    match item {
        SignItem::SignExpression(expression) => {
            application_at_expression_tail(&expression.expression, tail)
        }
        SignItem::FeatureExpression(expression) => {
            application_at_expression_tail(&expression.expression, tail)
        }
        SignItem::RoleExpression(expression) => {
            application_at_expression_tail(&expression.expression, tail)
        }
        _ => None,
    }
}

pub(crate) fn split_item_address(
    address: &NodeAddress,
) -> Option<(NodeAddress, &[AddressSegment])> {
    let item_index = address
        .0
        .iter()
        .position(|segment| matches!(segment, AddressSegment::Items(_)))?;
    let split = item_index + 1;
    Some((
        NodeAddress(address.0[..split].to_vec()),
        &address.0[split..],
    ))
}

pub(crate) fn root_case<'a, 'b>(
    item: &'a SignItem,
    tail: &'b [AddressSegment],
) -> Option<(&'a TypedCase, &'b [AddressSegment])> {
    match item {
        SignItem::SignExpression(expression) => {
            expression_case(&expression.expression).map(|case| (case, tail))
        }
        SignItem::FeatureExpression(expression) => {
            expression_case(&expression.expression).map(|case| (case, tail))
        }
        SignItem::RoleExpression(expression) => {
            expression_case(&expression.expression).map(|case| (case, tail))
        }
        // 塌陷後不再有 `CaseExpression` 那一跳:branches 直接掛在 item 位址上。
        SignItem::Realization(realization) => Some((&realization.expression, tail)),
        _ => None,
    }
}

pub(crate) fn root_case_mut<'a, 'b>(
    item: &'a mut SignItem,
    tail: &'b [AddressSegment],
) -> Option<(&'a mut TypedCase, &'b [AddressSegment])> {
    match item {
        SignItem::SignExpression(expression) => {
            expression_case_mut(&mut expression.expression).map(|case| (case, tail))
        }
        SignItem::FeatureExpression(expression) => {
            expression_case_mut(&mut expression.expression).map(|case| (case, tail))
        }
        SignItem::RoleExpression(expression) => {
            expression_case_mut(&mut expression.expression).map(|case| (case, tail))
        }
        SignItem::Realization(realization) => Some((&mut realization.expression, tail)),
        _ => None,
    }
}

pub(crate) fn expression_case(expression: &Expression) -> Option<&TypedCase> {
    match expression {
        Expression::Case(case) => Some(case),
        Expression::Projection { value, .. } => expression_case(value),
        _ => None,
    }
}

pub(crate) fn expression_case_mut(expression: &mut Expression) -> Option<&mut TypedCase> {
    match expression {
        Expression::Case(case) => Some(case),
        Expression::Projection { value, .. } => expression_case_mut(value),
        _ => None,
    }
}

pub(crate) fn case_at_tail<'a>(
    case: &'a TypedCase,
    tail: &[AddressSegment],
) -> Option<&'a TypedCase> {
    if tail.is_empty() {
        return Some(case);
    }
    let [AddressSegment::CaseBranches(index), AddressSegment::CaseResult, rest @ ..] = tail else {
        return None;
    };
    expression_case_at_tail(&case.branches.get(*index)?.result, rest)
}

pub(crate) fn expression_case_at_tail<'a>(
    expression: &'a Expression,
    tail: &[AddressSegment],
) -> Option<&'a TypedCase> {
    match expression {
        Expression::Case(case) => case_at_tail(case, tail),
        Expression::Projection { value, .. } => expression_case_at_tail(value, tail),
        _ => None,
    }
}

pub(crate) fn case_at_tail_mut<'a>(
    case: &'a mut TypedCase,
    tail: &[AddressSegment],
) -> Option<&'a mut TypedCase> {
    if tail.is_empty() {
        return Some(case);
    }
    let [AddressSegment::CaseBranches(index), AddressSegment::CaseResult, rest @ ..] = tail else {
        return None;
    };
    expression_case_at_tail_mut(&mut case.branches.get_mut(*index)?.result, rest)
}

pub(crate) fn expression_case_at_tail_mut<'a>(
    expression: &'a mut Expression,
    tail: &[AddressSegment],
) -> Option<&'a mut TypedCase> {
    match expression {
        Expression::Case(case) => case_at_tail_mut(case, tail),
        Expression::Projection { value, .. } => expression_case_at_tail_mut(value, tail),
        _ => None,
    }
}

pub(crate) fn application_at_case_tail<'a>(
    case: &'a TypedCase,
    tail: &[AddressSegment],
) -> Option<&'a SignApplication> {
    let [AddressSegment::CaseBranches(index), AddressSegment::CaseResult, rest @ ..] = tail else {
        return None;
    };
    application_at_expression_tail(&case.branches.get(*index)?.result, rest)
}

pub(crate) fn application_at_expression_tail<'a>(
    expression: &'a Expression,
    tail: &[AddressSegment],
) -> Option<&'a SignApplication> {
    match expression {
        Expression::SignApplication(application) | Expression::PhonInterpolation(application) => {
            application_at_tail(application, tail)
        }
        Expression::Projection { value, .. } => application_at_expression_tail(value, tail),
        Expression::Case(case) => application_at_case_tail(case, tail),
        _ => None,
    }
}

pub(crate) fn application_at_tail<'a>(
    application: &'a SignApplication,
    tail: &[AddressSegment],
) -> Option<&'a SignApplication> {
    if tail.is_empty() {
        return Some(application);
    }
    if let [AddressSegment::ApplicationCallee, rest @ ..] = tail {
        return application_at_tail(application.callee.application()?, rest);
    }
    let [AddressSegment::ApplicationArguments(index), rest @ ..] = tail else {
        return None;
    };
    match &application.arguments.get(*index)?.value {
        SignArgumentValue::Application(nested) => application_at_tail(nested, rest),
        _ => None,
    }
}

pub(crate) fn application_at_case_tail_mut<'a>(
    case: &'a mut TypedCase,
    tail: &[AddressSegment],
) -> Option<&'a mut SignApplication> {
    let [AddressSegment::CaseBranches(index), AddressSegment::CaseResult, rest @ ..] = tail else {
        return None;
    };
    application_at_expression_tail_mut(&mut case.branches.get_mut(*index)?.result, rest)
}

pub(crate) fn application_at_expression_tail_mut<'a>(
    expression: &'a mut Expression,
    tail: &[AddressSegment],
) -> Option<&'a mut SignApplication> {
    match expression {
        Expression::SignApplication(application) | Expression::PhonInterpolation(application) => {
            application_at_tail_mut(application, tail)
        }
        Expression::Projection { value, .. } => application_at_expression_tail_mut(value, tail),
        Expression::Case(case) => application_at_case_tail_mut(case, tail),
        _ => None,
    }
}

pub(crate) fn application_at_tail_mut<'a>(
    application: &'a mut SignApplication,
    tail: &[AddressSegment],
) -> Option<&'a mut SignApplication> {
    if tail.is_empty() {
        return Some(application);
    }
    if let [AddressSegment::ApplicationCallee, rest @ ..] = tail {
        return application_at_tail_mut(application.callee.application_mut()?, rest);
    }
    let [AddressSegment::ApplicationArguments(index), rest @ ..] = tail else {
        return None;
    };
    match &mut application.arguments.get_mut(*index)?.value {
        SignArgumentValue::Application(nested) => application_at_tail_mut(nested, rest),
        _ => None,
    }
}

pub(crate) fn parse_belongs_target(value: &str) -> (String, Vec<String>) {
    conlang_observability::trace_entry!("changeset::edit::access", "parse_belongs_target");
    conlang_language::type_ref::TypeRef::parse(value)
        .map(|value| value.split_mount())
        .unwrap_or_else(|_| (value.to_owned(), vec![]))
}

pub(crate) fn members_at<'a>(
    language: &'a Language,
    address: &NodeAddress,
) -> Result<&'a Language, EditError> {
    let (scope, tail) = language
        .scope_at_address(&address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let [owner] = tail else {
        return Err(EditError::FieldMismatch("expected scope owner".into()));
    };
    scope
        .members_at(owner)
        .ok_or_else(|| EditError::FieldMismatch("expected Sign or trait scope".into()))
}
pub(crate) fn members_at_mut<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Result<&'a mut Language, EditError> {
    let (scope, tail) = language
        .scope_at_address_mut(&address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let [owner] = tail else {
        return Err(EditError::FieldMismatch("expected scope owner".into()));
    };
    scope
        .members_at_mut(owner)
        .ok_or_else(|| EditError::FieldMismatch("expected Sign or trait scope".into()))
}

pub(crate) fn trait_at<'a>(
    language: &'a Language,
    address: &NodeAddress,
) -> Result<&'a TraitDef, EditError> {
    let (language, local_address) = language
        .scope_at_address(&address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let address = &NodeAddress(local_address.to_vec());

    conlang_observability::trace_entry!("changeset::edit::access", "trait_at");
    let [AddressSegment::Traits(index)] = address.0.as_slice() else {
        return Err(EditError::FieldMismatch(
            "expected trait address".to_owned(),
        ));
    };
    language
        .traits
        .get(*index)
        .ok_or_else(|| EditError::FieldMismatch("trait address is stale".to_owned()))
}

pub(crate) fn trait_at_mut<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Result<&'a mut TraitDef, EditError> {
    let (language, local_address) = language
        .scope_at_address_mut(&address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let address = &NodeAddress(local_address.to_vec());

    conlang_observability::trace_entry!("changeset::edit::access", "trait_at_mut");
    let [AddressSegment::Traits(index)] = address.0.as_slice() else {
        return Err(EditError::FieldMismatch(
            "expected trait address".to_owned(),
        ));
    };
    language
        .traits
        .get_mut(*index)
        .ok_or_else(|| EditError::FieldMismatch("trait address is stale".to_owned()))
}

pub(crate) fn sign_at_mut<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Result<&'a mut SignDef, EditError> {
    let (language, local_address) = language
        .scope_at_address_mut(&address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let address = &NodeAddress(local_address.to_vec());

    conlang_observability::trace_entry!("changeset::edit::access", "sign_at_mut");
    let [AddressSegment::Signs(index)] = address.0.as_slice() else {
        return Err(EditError::FieldMismatch("expected sign address".to_owned()));
    };
    language
        .signs
        .get_mut(*index)
        .ok_or_else(|| EditError::FieldMismatch("sign address is stale".to_owned()))
}

pub(crate) fn items_at<'a>(
    language: &'a Language,
    parent: &NodeEntryV1,
) -> Result<&'a Vec<SignItem>, EditError> {
    let (language, local_address) = language
        .scope_at_address(&parent.address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let mut local_parent = parent.clone();
    local_parent.address = NodeAddress(local_address.to_vec());
    let parent = &local_parent;

    conlang_observability::trace_entry!("changeset::edit::access", "items_at");
    match parent.address.0.as_slice() {
        [AddressSegment::Signs(index)] => Ok(&language.signs[*index].items),
        [AddressSegment::Traits(trait_index), AddressSegment::Blocks(block)] => {
            Ok(&language.traits[*trait_index].blocks[*block].items)
        }
        _ if parent.kind == NodeKind::CaseBranch => {
            let branch = case_branch_at(language, &parent.address)?;
            let items = match &branch.result {
                Expression::SignFragment(items) | Expression::DimFragment { items, .. } => items,
                _ => {
                    return Err(EditError::FieldMismatch(
                        "case branch does not contain a context fragment".to_owned(),
                    ))
                }
            };
            Ok(items)
        }
        _ => Err(EditError::FieldMismatch(
            "parent has no item sequence".to_owned(),
        )),
    }
}

pub(crate) fn items_at_mut<'a>(
    language: &'a mut Language,
    parent: &NodeEntryV1,
) -> Result<&'a mut Vec<SignItem>, EditError> {
    let (language, local_address) = language
        .scope_at_address_mut(&parent.address.0)
        .ok_or_else(|| EditError::FieldMismatch("invalid lexical scope".into()))?;
    let mut local_parent = parent.clone();
    local_parent.address = NodeAddress(local_address.to_vec());
    let parent = &local_parent;

    conlang_observability::trace_entry!("changeset::edit::access", "items_at_mut");
    match parent.address.0.as_slice() {
        [AddressSegment::Signs(index)] => Ok(&mut language.signs[*index].items),
        [AddressSegment::Traits(trait_index), AddressSegment::Blocks(block)] => {
            Ok(&mut language.traits[*trait_index].blocks[*block].items)
        }
        _ if parent.kind == NodeKind::CaseBranch => {
            let branch = case_branch_at_mut(language, &parent.address)?;
            let items = match &mut branch.result {
                Expression::SignFragment(items) | Expression::DimFragment { items, .. } => items,
                _ => {
                    return Err(EditError::FieldMismatch(
                        "case branch does not contain a context fragment".to_owned(),
                    ))
                }
            };
            Ok(items)
        }
        _ => Err(EditError::FieldMismatch(
            "parent has no item sequence".to_owned(),
        )),
    }
}

pub(crate) fn item_at_address<'a>(
    language: &'a Language,
    address: &NodeAddress,
) -> Option<&'a SignItem> {
    let (language, local_address) = language.scope_at_address(&address.0)?;
    let address = &NodeAddress(local_address.to_vec());

    fn expression_item_at<'a>(
        expression: &'a Expression,
        path: &[AddressSegment],
    ) -> Option<&'a SignItem> {
        match expression {
            Expression::Projection { value, .. } => expression_item_at(value, path),
            Expression::Case(case) => {
                let [AddressSegment::CaseBranches(branch), rest @ ..] = path else {
                    return None;
                };
                let result = &case.branches.get(*branch)?.result;
                match rest {
                    [AddressSegment::Items(item), tail @ ..] => {
                        let items = match result {
                            Expression::SignFragment(items)
                            | Expression::DimFragment { items, .. } => items,
                            _ => return None,
                        };
                        nested_item_at(items.get(*item)?, tail)
                    }
                    [AddressSegment::CaseResult, tail @ ..] => expression_item_at(result, tail),
                    _ => None,
                }
            }
            Expression::SignFragment(items) | Expression::DimFragment { items, .. } => {
                let [AddressSegment::Items(item), tail @ ..] = path else {
                    return None;
                };
                nested_item_at(items.get(*item)?, tail)
            }
            _ => None,
        }
    }

    fn nested_item_at<'a>(item: &'a SignItem, path: &[AddressSegment]) -> Option<&'a SignItem> {
        if path.is_empty() {
            return Some(item);
        }
        match item {
            SignItem::SignExpression(expression) => {
                expression_item_at(&expression.expression, path)
            }
            SignItem::FeatureExpression(expression) => {
                expression_item_at(&expression.expression, path)
            }
            SignItem::RoleExpression(expression) => {
                expression_item_at(&expression.expression, path)
            }
            SignItem::Realization(realization) => {
                let case = &realization.expression;
                let [AddressSegment::CaseBranches(branch), rest @ ..] = path else {
                    return None;
                };
                let result = &case.branches.get(*branch)?.result;
                match rest {
                    [AddressSegment::Items(index), nested @ ..] => {
                        let items = match result {
                            Expression::SignFragment(items)
                            | Expression::DimFragment { items, .. } => items,
                            _ => return None,
                        };
                        nested_item_at(items.get(*index)?, nested)
                    }
                    [AddressSegment::CaseResult, nested @ ..] => expression_item_at(result, nested),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    let (root, tail) = match address.0.as_slice() {
        [AddressSegment::Signs(sign), AddressSegment::Items(item), tail @ ..] => {
            (language.signs.get(*sign)?.items.get(*item)?, tail)
        }
        [AddressSegment::Traits(trait_index), AddressSegment::Blocks(block), AddressSegment::Items(item), tail @ ..] => {
            (
                language
                    .traits
                    .get(*trait_index)?
                    .blocks
                    .get(*block)?
                    .items
                    .get(*item)?,
                tail,
            )
        }
        _ => return None,
    };
    nested_item_at(root, tail)
}

pub(crate) fn item_at_address_mut_option<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Option<&'a mut SignItem> {
    let (language, local_address) = language.scope_at_address_mut(&address.0)?;
    let address = &NodeAddress(local_address.to_vec());

    fn expression_item_at_mut<'a>(
        expression: &'a mut Expression,
        path: &[AddressSegment],
    ) -> Option<&'a mut SignItem> {
        match expression {
            Expression::Projection { value, .. } => expression_item_at_mut(value, path),
            Expression::Case(case) => {
                let [AddressSegment::CaseBranches(branch), rest @ ..] = path else {
                    return None;
                };
                let result = &mut case.branches.get_mut(*branch)?.result;
                match rest {
                    [AddressSegment::Items(item), tail @ ..] => {
                        let items = match result {
                            Expression::SignFragment(items)
                            | Expression::DimFragment { items, .. } => items,
                            _ => return None,
                        };
                        nested_item_at_mut(items.get_mut(*item)?, tail)
                    }
                    [AddressSegment::CaseResult, tail @ ..] => expression_item_at_mut(result, tail),
                    _ => None,
                }
            }
            Expression::SignFragment(items) | Expression::DimFragment { items, .. } => {
                let [AddressSegment::Items(item), tail @ ..] = path else {
                    return None;
                };
                nested_item_at_mut(items.get_mut(*item)?, tail)
            }
            _ => None,
        }
    }

    fn nested_item_at_mut<'a>(
        item: &'a mut SignItem,
        path: &[AddressSegment],
    ) -> Option<&'a mut SignItem> {
        if path.is_empty() {
            return Some(item);
        }
        match item {
            SignItem::SignExpression(expression) => {
                expression_item_at_mut(&mut expression.expression, path)
            }
            SignItem::FeatureExpression(expression) => {
                expression_item_at_mut(&mut expression.expression, path)
            }
            SignItem::RoleExpression(expression) => {
                expression_item_at_mut(&mut expression.expression, path)
            }
            SignItem::Realization(realization) => {
                let case = &mut realization.expression;
                let [AddressSegment::CaseBranches(branch), rest @ ..] = path else {
                    return None;
                };
                let result = &mut case.branches.get_mut(*branch)?.result;
                match rest {
                    [AddressSegment::Items(index), nested @ ..] => {
                        let items = match result {
                            Expression::SignFragment(items)
                            | Expression::DimFragment { items, .. } => items,
                            _ => return None,
                        };
                        nested_item_at_mut(items.get_mut(*index)?, nested)
                    }
                    [AddressSegment::CaseResult, nested @ ..] => {
                        expression_item_at_mut(result, nested)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    let (root, tail) = match address.0.as_slice() {
        [AddressSegment::Signs(sign), AddressSegment::Items(item), tail @ ..] => {
            (language.signs.get_mut(*sign)?.items.get_mut(*item)?, tail)
        }
        [AddressSegment::Traits(trait_index), AddressSegment::Blocks(block), AddressSegment::Items(item), tail @ ..] => {
            (
                language
                    .traits
                    .get_mut(*trait_index)?
                    .blocks
                    .get_mut(*block)?
                    .items
                    .get_mut(*item)?,
                tail,
            )
        }
        _ => return None,
    };
    nested_item_at_mut(root, tail)
}

pub(crate) fn item_at_address_mut<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Result<&'a mut SignItem, EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "item_at_address_mut");
    item_at_address_mut_option(language, address)
        .ok_or_else(|| EditError::FieldMismatch("item address is stale".to_owned()))
}

pub(crate) fn rule_at<'a>(
    language: &'a Language,
    address: &NodeAddress,
) -> Result<&'a Rule, EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "rule_at");
    match item_at_address(language, address) {
        Some(SignItem::Rule(rule) | SignItem::FeatureRule(rule)) => Ok(rule),
        _ => Err(EditError::FieldMismatch("expected rule address".to_owned())),
    }
}

pub(crate) fn rule_at_mut<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Result<&'a mut Rule, EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "rule_at_mut");
    match item_at_address_mut(language, address)? {
        SignItem::Rule(rule) | SignItem::FeatureRule(rule) => Ok(rule),
        _ => Err(EditError::FieldMismatch("expected rule address".to_owned())),
    }
}

pub(crate) fn is_phon_segment(segment: &AddressSegment) -> bool {
    matches!(
        segment,
        AddressSegment::PhonLeaf(_) | AddressSegment::PhonThen(_) | AddressSegment::PhonElse(_)
    )
}

/// Split an address into (rule-item address, phon path). When the address has no
/// phon segment the whole address is the rule and the phon path is empty (used
/// when a rule itself is the phon container — its `phon_block` root).
pub(crate) fn split_phon_address(address: &NodeAddress) -> (NodeAddress, Vec<AddressSegment>) {
    match address.0.iter().position(is_phon_segment) {
        Some(pos) => (
            NodeAddress(address.0[..pos].to_vec()),
            address.0[pos..].to_vec(),
        ),
        None => (address.clone(), Vec::new()),
    }
}

/// P46 S4: `Propagate` is a modifier, not an addressing level — unwrap it
/// transparently at every step so a propagate toggle never shifts an address.
pub(crate) fn walk_phon_block<'a>(
    block: &'a PhonBlock,
    path: &[AddressSegment],
) -> Option<&'a PhonBlock> {
    let block = match block {
        PhonBlock::Propagate(inner) => inner.as_ref(),
        other => other,
    };
    match path.split_first() {
        None => Some(block),
        Some((AddressSegment::PhonThen(index), rest)) => match block {
            PhonBlock::Then(elements) => walk_phon_block(elements.get(*index)?, rest),
            _ => None,
        },
        Some((AddressSegment::PhonElse(index), rest)) => match block {
            PhonBlock::Else(elements) => walk_phon_block(elements.get(*index)?, rest),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn walk_phon_block_mut<'a>(
    block: &'a mut PhonBlock,
    path: &[AddressSegment],
) -> Option<&'a mut PhonBlock> {
    let block = match block {
        PhonBlock::Propagate(inner) => inner.as_mut(),
        other => other,
    };
    match path.split_first() {
        None => Some(block),
        Some((AddressSegment::PhonThen(index), rest)) => match block {
            PhonBlock::Then(elements) => walk_phon_block_mut(elements.get_mut(*index)?, rest),
            _ => None,
        },
        Some((AddressSegment::PhonElse(index), rest)) => match block {
            PhonBlock::Else(elements) => walk_phon_block_mut(elements.get_mut(*index)?, rest),
            _ => None,
        },
        _ => None,
    }
}

/// The **raw** element slot at a `PhonThen`/`PhonElse` address — i.e. still
/// wrapped in `Propagate` if it carries the modifier. Used by the propagate
/// toggle, which must see and replace the wrapper itself.
pub(crate) fn phon_element_raw_mut<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Result<&'a mut PhonBlock, EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "phon_element_raw_mut");
    let (last, head) = address
        .0
        .split_last()
        .ok_or_else(|| EditError::FieldMismatch("expected phon element address".to_owned()))?;
    let index = match last {
        AddressSegment::PhonThen(index) | AddressSegment::PhonElse(index) => *index,
        _ => {
            return Err(EditError::FieldMismatch(
                "expected phon element address".to_owned(),
            ))
        }
    };
    let container = NodeAddress(head.to_vec());
    match phon_container_block_mut(language, &container)? {
        PhonBlock::Then(elements) | PhonBlock::Else(elements) => elements
            .get_mut(index)
            .ok_or_else(|| EditError::FieldMismatch("stale phon element index".to_owned())),
        _ => Err(EditError::FieldMismatch(
            "phon element parent is not a Then/Else".to_owned(),
        )),
    }
}

/// The `PhonBlock` addressed by a container node (a rule with a phon block, or a
/// `PhonBlockNode`).
pub(crate) fn phon_container_block<'a>(
    language: &'a Language,
    address: &NodeAddress,
) -> Result<&'a PhonBlock, EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "phon_container_block");
    let (rule_address, path) = split_phon_address(address);
    let root = rule_at(language, &rule_address)?
        .phon_block
        .as_ref()
        .ok_or_else(|| EditError::FieldMismatch("rule has no phon block".to_owned()))?;
    walk_phon_block(root, &path)
        .ok_or_else(|| EditError::FieldMismatch("stale phon block address".to_owned()))
}

pub(crate) fn phon_container_block_mut<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Result<&'a mut PhonBlock, EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "phon_container_block_mut");
    let (rule_address, path) = split_phon_address(address);
    let root = rule_at_mut(language, &rule_address)?
        .phon_block
        .as_mut()
        .ok_or_else(|| EditError::FieldMismatch("rule has no phon block".to_owned()))?;
    walk_phon_block_mut(root, &path)
        .ok_or_else(|| EditError::FieldMismatch("stale phon block address".to_owned()))
}

/// Direct addressable children of a phon block: `Leaf` → its statements
/// (`PhonLeaf`), `Then`/`Else` → their elements (`PhonThen`/`PhonElse`),
/// `Propagate` → transparently its inner block's children under `PhonPropagate`.
/// Mirrors `enumerate_phon_block` in the identity walker.
pub(crate) fn push_phon_children(
    block: &PhonBlock,
    base: &NodeAddress,
    out: &mut Vec<NodeAddress>,
) {
    match block {
        PhonBlock::Leaf(statements) => {
            for index in 0..statements.len() {
                out.push(base.child(AddressSegment::PhonLeaf(index)));
            }
        }
        PhonBlock::Then(elements) => {
            for index in 0..elements.len() {
                out.push(base.child(AddressSegment::PhonThen(index)));
            }
        }
        PhonBlock::Else(elements) => {
            for index in 0..elements.len() {
                out.push(base.child(AddressSegment::PhonElse(index)));
            }
        }
        // Transparent modifier: children keep the enclosing element's address.
        PhonBlock::Propagate(inner) => push_phon_children(inner, base, out),
    }
}

/// Mutable reference to a phon statement (a `Leaf` line). `address` ends in a
/// `PhonLeaf(index)` segment; its container block must be a `Leaf`.
pub(crate) fn phon_statement_at_mut<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Result<&'a mut String, EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "phon_statement_at_mut");
    let Some(&AddressSegment::PhonLeaf(index)) = address.0.last() else {
        return Err(EditError::FieldMismatch(
            "expected phon statement address".to_owned(),
        ));
    };
    let container = NodeAddress(address.0[..address.0.len() - 1].to_vec());
    match phon_container_block_mut(language, &container)? {
        PhonBlock::Leaf(statements) => statements
            .get_mut(index)
            .ok_or_else(|| EditError::FieldMismatch("stale phon statement index".to_owned())),
        _ => Err(EditError::FieldMismatch(
            "phon statement parent is not a Leaf".to_owned(),
        )),
    }
}

pub(crate) fn definition_at_mut<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Result<&'a mut Def, EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "definition_at_mut");
    match item_at_address_mut(language, address)? {
        SignItem::Def(value) => Ok(value),
        _ => Err(EditError::FieldMismatch(
            "expected definition address".to_owned(),
        )),
    }
}

pub(crate) fn slot_at_mut<'a>(
    language: &'a mut Language,
    address: &NodeAddress,
) -> Result<&'a mut Slot, EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "slot_at_mut");
    match item_at_address_mut(language, address)? {
        SignItem::Slot(value) => Ok(value),
        _ => Err(EditError::FieldMismatch("expected slot address".to_owned())),
    }
}

pub(crate) fn set_rule_branch(
    language: &mut Language,
    address: &NodeAddress,
    value: String,
) -> Result<(), EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "set_rule_branch");
    let parent = address.parent().ok_or(EditError::RootImmutable)?;
    let (index, chain, field) = match address.0.last() {
        Some(AddressSegment::RuleElse(index)) => {
            let rule = rule_at_mut(language, &parent)?;
            reject_flat_field_on_phon_block(rule, "else")?;
            (*index, &mut rule.else_chain, "else")
        }
        Some(AddressSegment::RuleThen(index)) => {
            let rule = rule_at_mut(language, &parent)?;
            reject_flat_field_on_phon_block(rule, "then")?;
            (*index, &mut rule.then_chain, "then")
        }
        _ => return Err(EditError::FieldMismatch("expected rule branch".to_owned())),
    };
    let slot = chain.get_mut(index).ok_or_else(|| {
        EditError::FieldMismatch(format!("`{field}[{index}]` is out of range on this rule"))
    })?;
    *slot = value;
    Ok(())
}

/// P46 取徑 A 的不可見欄位閘門。`phon_block.is_some()` 時 printer 只印
/// `name:`(+ `stage:`)+ 巢狀 block(見 `language::printer::push_rule`),
/// `body`/`dim`/`else_chain`/`then_chain` 一概不落地——寫進去的值會在下一次
/// canonical round-trip 蒸發。這種**靜默吞掉**最糟:`.chg` 宣稱做了一件沒發生的事,
/// 而文件逐位元不變,replay 決定性(P26)與三道 digest 都抓不到。故一律明確報錯,
/// 訊息指向真正生效的定址(`.leaf[k].body` / `.then[n]` / `.else[n]`)。
///
/// `stage` **不在**此列:它有 block 內 `stage:` 的 surface 形,編輯真的落地。
/// `stage:` 不是語句,是 rule 級屬性(引擎 `lower.rs` 掃全樹取一值、lower 時
/// 自 leaf 丟棄;`.lang` parser 於解析時提升進 `Rule.stage`)。若放它從語句通道
/// 進來,下一次 round-trip 會把它從 Leaf 提走——那個語句節點就此消失,成為
/// 另一種形式的靜默吞掉。單一資訊源(實作原則 3):stratum 只有 `.stage` 一個入口。
pub(crate) fn reject_stage_statement(text: &str) -> Result<(), EditError> {
    conlang_observability::trace_entry!("changeset::edit::access", "reject_stage_statement");
    if !text.trim().starts_with("stage:") {
        return Ok(());
    }
    Err(EditError::FieldMismatch(
        "`stage:` is a rule-level attribute, not a phon statement — \
         write `update <rule>.stage = stem|word|phrase` instead"
            .to_owned(),
    ))
}

pub(crate) fn reject_flat_field_on_phon_block(rule: &Rule, field: &str) -> Result<(), EditError> {
    conlang_observability::trace_entry!(
        "changeset::edit::access",
        "reject_flat_field_on_phon_block"
    );
    if rule.phon_block.is_none() {
        return Ok(());
    }
    let hint = match field {
        "body" | "else" | "then" => {
            "address the statement itself — `.leaf[k].body` inside this rule, \
             descending through `.then[n]`/`.else[n]` when the block is nested"
        }
        // dim 在結構化 block 下沒有 surface 語法可承載(printer 不印維度標記,
        // 且 structured block 依 P46 限 phon 維),故無從表達,也就無從編輯。
        _ => {
            "a structured phon block carries no dimension marker in `.lang` and is \
              phon-only by P46; there is no surface syntax for this field here"
        }
    };
    Err(EditError::FieldMismatch(format!(
        "`{field}` has no effect on a rule carrying a structured phon block (P46): \
         the canonical printer emits only the block, so the write would vanish on \
         round-trip — {hint}"
    )))
}

#[derive(Debug)]
pub(crate) struct SlotRenameScope {
    pub(crate) trait_indices: BTreeSet<usize>,
    pub(crate) sign_indices: BTreeSet<usize>,
    pub(crate) callee_names: BTreeSet<String>,
}

pub(crate) fn field_mismatch(node: &NodeEntryV1, field: &str) -> EditError {
    EditError::FieldMismatch(format!(
        "{field} is not editable on {:?} {}",
        node.kind, node.id
    ))
}
