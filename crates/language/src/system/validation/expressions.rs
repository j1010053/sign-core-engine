//! Debug this module with `CONLANG_LOG=language::system::validation::expressions=debug`; logs go to the host subscriber.
//! Context-typed expressions, callable references and application cycles.

use super::super::bundle::pattern_covers;
use super::{language_wide_features, paradigm_parameters, visible_features};
use crate::diagnostic::{Diagnostic, DiagnosticSource, Severity, ValidationReport};
use crate::ontology::OntologyRegistry;
use crate::{
    construction, synchronic, CaseCondition, CaseSelection, Dim, Expression, Language,
    SignApplication, SignArgumentValue, SignItem,
};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::system) fn validate_fp_expressions(
    language: &Language,
    registry: &OntologyRegistry,
    report: &mut ValidationReport,
) {
    conlang_observability::trace_entry!(
        "language::system::validation::expressions",
        "validate_fp_expressions"
    );
    fn application_and_nested<'a>(
        application: &'a SignApplication,
        output: &mut Vec<&'a SignApplication>,
    ) {
        output.push(application);
        if let Some(nested) = application.callee.application() {
            application_and_nested(nested, output);
        }
        for argument in &application.arguments {
            if let SignArgumentValue::Application(nested) = &argument.value {
                application_and_nested(nested, output);
            }
        }
    }

    fn applications<'a>(expression: &'a Expression, output: &mut Vec<&'a SignApplication>) {
        match expression {
            Expression::SignApplication(application)
            | Expression::PhonInterpolation(application) => {
                application_and_nested(application, output);
            }
            Expression::SignFragment(items) | Expression::DimFragment { items, .. } => {
                for item in items {
                    match item {
                        SignItem::SignExpression(expression) => {
                            applications(&expression.expression, output)
                        }
                        SignItem::FeatureExpression(expression) => {
                            applications(&expression.expression, output)
                        }
                        SignItem::RoleExpression(expression) => {
                            applications(&expression.expression, output)
                        }
                        SignItem::Realization(realization) => {
                            for branch in &realization.expression.branches {
                                applications(&branch.result, output);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Expression::Projection { value, .. } => applications(value, output),
            // Nested cases are visited by the enclosing validation queue, so
            // only inspect direct branch expressions here.
            Expression::Case(_) => {}
            Expression::ImplicitBase => {}
            _ => {}
        }
    }

    fn expression_matches_type(expression: &Expression, expected: &crate::ExpressionType) -> bool {
        match (expression, expected) {
            (Expression::SignApplication(_), crate::ExpressionType::SignContext)
            | (Expression::SignFragment(_), crate::ExpressionType::SignContext)
            | (Expression::SelfSign, crate::ExpressionType::SignContext)
            | (Expression::PhonInterpolation(_), crate::ExpressionType::PhonContext)
            | (Expression::PhonTemplate(_), crate::ExpressionType::PhonContext)
            | (Expression::EnumValue(_), crate::ExpressionType::Feature { .. })
            | (Expression::Slot(_), crate::ExpressionType::Role { .. })
            | (Expression::ImplicitBase, _) => true,
            (Expression::DimFragment { dim: Dim::Syn, .. }, crate::ExpressionType::SynContext)
            | (Expression::DimFragment { dim: Dim::Sem, .. }, crate::ExpressionType::SemContext)
            | (
                Expression::DimFragment { dim: Dim::Prag, .. },
                crate::ExpressionType::PragContext,
            )
            // P93:phon 分支 body(深層模板 + 規則)。
            | (
                Expression::DimFragment { dim: Dim::Phon, .. },
                crate::ExpressionType::PhonContext,
            ) => true,
            (
                Expression::Projection {
                    value,
                    dimension: crate::SignProjection::Phon,
                },
                crate::ExpressionType::PhonContext,
            ) => matches!(value.as_ref(), Expression::SignApplication(_)),
            (Expression::Case(nested), expected) => {
                &nested.expected == expected
                    && nested
                        .branches
                        .iter()
                        .all(|branch| expression_matches_type(&branch.result, expected))
            }
            _ => false,
        }
    }

    fn context_dim(expected: &crate::ExpressionType) -> Option<Dim> {
        match expected {
            crate::ExpressionType::SynContext => Some(Dim::Syn),
            crate::ExpressionType::SemContext => Some(Dim::Sem),
            crate::ExpressionType::PragContext => Some(Dim::Prag),
            _ => None,
        }
    }

    fn item_allowed_in_context(item: &SignItem, dim: Dim) -> bool {
        match item {
            // `pass` 是塊層級的標記,不屬於任何維度區塊
            SignItem::Pass => false,
            SignItem::FeatureDecl(value) => value.dim == dim,
            SignItem::FeatureValue(value) => value.dim == dim,
            SignItem::FeatureExpression(value) => value.dim == dim,
            SignItem::FeatureRule(rule) | SignItem::Rule(rule) => rule.dim == dim,
            // 義項與衍生邊只屬 sem 維(《修補05》§10.3)。
            SignItem::Sense(_) | SignItem::SenseEdge(_) => dim == Dim::Sem,
            SignItem::PhonPart(_) => dim == Dim::Phon,
            SignItem::Def(definition) => definition
                .path
                .strip_prefix(dim.keyword())
                .is_some_and(|suffix| suffix.starts_with('.')),
            SignItem::SignExpression(expression) => match &expression.expression {
                Expression::Case(case) => context_dim(&case.expected) == Some(dim),
                _ => false,
            },
            SignItem::Slot(_)
            | SignItem::SlotMap(_)
            | SignItem::SlotFeatureBinding(_)
            | SignItem::Constraint(_) => dim == Dim::Syn,
            SignItem::RoleDecl(_) | SignItem::RoleBinding(_) | SignItem::RoleExpression(_) => {
                dim == Dim::Sem
            }
            SignItem::TraitMount {
                kind: crate::TraitMountKind::Whole | crate::TraitMountKind::Block(_),
                ..
            }
            | SignItem::TraitMount {
                name: _,
                kind: crate::TraitMountKind::Declaration,
                ..
            }
            | SignItem::Realization(_) => false,
        }
    }

    let mut calls = BTreeMap::<String, Vec<String>>::new();
    let filler_features = language_wide_features(language, registry);
    for local in &language.signs {
        let effective = registry.effective_sign(local);
        let local_parameters = construction::parameters_of(&effective);
        let local_slots = construction::slots_of(&effective);
        let local_features = visible_features(&effective);
        let mut local_feature_domains = BTreeMap::<String, Vec<String>>::new();
        for declaration in effective.items.iter().filter_map(|item| match item {
            SignItem::FeatureDecl(declaration) => Some(declaration),
            _ => None,
        }) {
            local_feature_domains.insert(
                format!("{}.{}", declaration.dim.keyword(), declaration.name),
                declaration.values.clone(),
            );
        }
        let mut cases = effective
            .items
            .iter()
            .filter_map(|item| match item {
                SignItem::SignExpression(expression) => match &expression.expression {
                    Expression::Case(case) => Some((
                        case.as_ref(),
                        case.expected.clone(),
                        match &case.expected {
                            crate::ExpressionType::SignContext => "sign",
                            crate::ExpressionType::SynContext => "syn",
                            crate::ExpressionType::SemContext => "sem",
                            crate::ExpressionType::PragContext => "prag",
                            _ => "sign.expression",
                        },
                    )),
                    _ => None,
                },
                SignItem::Realization(realization) => Some((
                    &realization.expression,
                    crate::ExpressionType::PhonContext,
                    "phon.realization",
                )),
                SignItem::FeatureExpression(expression) => match &expression.expression {
                    Expression::Case(case) => Some((
                        case.as_ref(),
                        crate::ExpressionType::Feature {
                            dim: expression.dim,
                            name: expression.name.clone(),
                        },
                        "feature",
                    )),
                    _ => None,
                },
                SignItem::RoleExpression(expression) => match &expression.expression {
                    Expression::Case(case) => Some((
                        case.as_ref(),
                        crate::ExpressionType::Role {
                            name: expression.name.clone(),
                        },
                        "sem.roles",
                    )),
                    _ => None,
                },
                _ => None,
            })
            .collect::<Vec<_>>();
        let mut owner_calls = Vec::new();
        for item in &effective.items {
            if let SignItem::SlotMap(crate::SlotMapOp::AutoFillCall { filler, .. }) = item {
                application_and_nested(filler, &mut owner_calls);
            }
        }
        let mut case_index = 0;
        while case_index < cases.len() {
            let (case, site_type, site) = cases[case_index].clone();
            case_index += 1;
            if case.expected != site_type {
                report.push(Diagnostic::new(
                    Severity::Error,
                    "CASE_CONTEXT_TYPE_MISMATCH",
                    format!(
                        "sign {:?} has {:?} case in {site} context expecting {:?}",
                        local.name, case.expected, site_type
                    ),
                ));
            }
            if case.scrutinee.is_some() && !case.match_features.is_empty() {
                report.push(Diagnostic::new(
                    Severity::Error,
                    "CASE_MULTIPLE_MATCH_INPUTS",
                    format!(
                        "sign {:?} case cannot combine a scrutinee with bundle-match features",
                        local.name
                    ),
                ));
            }
            let mut seen_features = BTreeSet::new();
            for feature in &case.match_features {
                if !seen_features.insert(feature) {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "CASE_BUNDLE_DUPLICATE_FEATURE",
                        format!(
                            "sign {:?} bundle match declares feature {feature:?} more than once",
                            local.name
                        ),
                    ));
                }
                if !local_feature_domains.contains_key(feature) {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "CASE_BUNDLE_UNKNOWN_FEATURE",
                        format!(
                            "sign {:?} bundle match reads undeclared typed feature {feature:?}",
                            local.name
                        ),
                    ));
                }
            }
            let mut saw_fallback = false;
            let mut prior_bundle_patterns = Vec::<Vec<Option<String>>>::new();
            for branch in &case.branches {
                let is_fallback =
                    matches!(branch.condition, CaseCondition::Base | CaseCondition::Else);
                if is_fallback {
                    if saw_fallback {
                        report.push(Diagnostic::new(
                            Severity::Error,
                            match case.selection {
                                CaseSelection::FirstMatch => "CASE_MULTIPLE_BASE",
                                CaseSelection::Accumulate => "WHEN_MULTIPLE_ELSE",
                            },
                            format!(
                                "sign {:?} has more than one {:?} fallback branch",
                                local.name, case.selection
                            ),
                        ));
                    }
                    saw_fallback = true;
                } else if saw_fallback {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        match case.selection {
                            CaseSelection::FirstMatch => "CASE_BRANCH_AFTER_BASE",
                            CaseSelection::Accumulate => "WHEN_BRANCH_AFTER_ELSE",
                        },
                        format!(
                            "sign {:?} has a branch after its {:?} fallback",
                            local.name, case.selection
                        ),
                    ));
                }
                match &branch.condition {
                    CaseCondition::Guard(guard) => {
                        for conjunct in guard.split("&&").map(str::trim) {
                            if let Err(error) = synchronic::validate_realization_guard(
                                conjunct,
                                registry,
                                &local_slots,
                                &local_features,
                                &filler_features,
                            ) {
                                report.push(
                                    Diagnostic::new(
                                        Severity::Error,
                                        "CASE_INVALID_GUARD",
                                        format!("sign {:?}: {error}", local.name),
                                    )
                                    .with_sources(vec![
                                        DiagnosticSource {
                                            owner: local.name.clone(),
                                            path: Some(site.to_owned()),
                                            location: branch.source,
                                        },
                                    ]),
                                );
                            }
                        }
                    }
                    CaseCondition::Bundle(values) => {
                        if case.match_features.is_empty() {
                            report.push(Diagnostic::new(
                                Severity::Error,
                                "CASE_BUNDLE_HEADER_MISSING",
                                format!(
                                    "sign {:?} has a bundle row without a bundle-match header",
                                    local.name
                                ),
                            ));
                        }
                        if values.len() != case.match_features.len() {
                            report.push(Diagnostic::new(
                                Severity::Error,
                                "CASE_BUNDLE_ARITY_MISMATCH",
                                format!(
                                    "sign {:?} bundle row has {} value(s), expected {}",
                                    local.name,
                                    values.len(),
                                    case.match_features.len()
                                ),
                            ));
                        }
                        for (feature, value) in case.match_features.iter().zip(values) {
                            let Some(value) = value else {
                                continue;
                            };
                            if let Some(domain) = local_feature_domains.get(feature) {
                                if !domain.contains(value) {
                                    report.push(
                                        Diagnostic::new(
                                            Severity::Error,
                                            "CASE_BUNDLE_VALUE_OUT_OF_DOMAIN",
                                            format!(
                                                "sign {:?} bundle row value {value:?} is outside {} = enum({})",
                                                local.name,
                                                feature,
                                                domain.join(", ")
                                            ),
                                        )
                                        .with_sources(vec![DiagnosticSource {
                                            owner: local.name.clone(),
                                            path: Some(site.to_owned()),
                                            location: branch.source,
                                        }]),
                                    );
                                }
                            }
                        }
                        if case.selection == CaseSelection::FirstMatch
                            && prior_bundle_patterns
                                .iter()
                                .any(|prior| pattern_covers(prior, values))
                        {
                            report.push(
                                Diagnostic::new(
                                    Severity::Warning,
                                    "CASE_BUNDLE_BRANCH_SHADOWED",
                                    format!(
                                        "sign {:?} has a bundle row shadowed by an earlier row",
                                        local.name
                                    ),
                                )
                                .with_sources(vec![
                                    DiagnosticSource {
                                        owner: local.name.clone(),
                                        path: Some(site.to_owned()),
                                        location: branch.source,
                                    },
                                ]),
                            );
                        }
                        prior_bundle_patterns.push(values.clone());
                    }
                    CaseCondition::Base => {
                        if case.selection != CaseSelection::FirstMatch {
                            report.push(Diagnostic::new(
                                Severity::Error,
                                "WHEN_BASE_NOT_ALLOWED",
                                format!("sign {:?} uses `base` in `when`", local.name),
                            ));
                        }
                    }
                    CaseCondition::Else => {
                        if case.selection != CaseSelection::Accumulate {
                            report.push(Diagnostic::new(
                                Severity::Error,
                                "CASE_ELSE_NOT_ALLOWED",
                                format!("sign {:?} uses `else` in `case`", local.name),
                            ));
                        }
                    }
                    CaseCondition::Equals(_) => {}
                }
                if !case.match_features.is_empty()
                    && matches!(
                        branch.condition,
                        CaseCondition::Guard(_) | CaseCondition::Equals(_)
                    )
                {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "CASE_BUNDLE_ROW_REQUIRED",
                        format!(
                            "sign {:?} bundle match requires `[value, ...]` rows",
                            local.name
                        ),
                    ));
                }
                if matches!(branch.result, Expression::ImplicitBase)
                    && !(case.selection == CaseSelection::FirstMatch
                        && matches!(branch.condition, CaseCondition::Base))
                {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "CASE_IMPLICIT_BASE_OUTSIDE_BASE_BRANCH",
                        format!(
                            "sign {:?} uses an empty result outside a `case` `base:` branch",
                            local.name
                        ),
                    ));
                }
                if !matches!(case.expected, crate::ExpressionType::SignContext)
                    && !branch.belongs.is_empty()
                {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "CASE_BELONGS_TYPE_MISMATCH",
                        format!("sign {:?} uses belongs in a non-Sign case", local.name),
                    ));
                }
                if !expression_matches_type(&branch.result, &site_type) {
                    report.push(
                        Diagnostic::new(
                            Severity::Error,
                            "CASE_BRANCH_TYPE_MISMATCH",
                            format!(
                                "sign {:?} case in {site} returns {:?}, expected {:?}",
                                local.name, branch.result, site_type
                            ),
                        )
                        .with_sources(vec![DiagnosticSource {
                            owner: local.name.clone(),
                            path: Some(site.to_owned()),
                            location: branch.source,
                        }]),
                    );
                }
                if case.selection == CaseSelection::Accumulate {
                    if !matches!(
                        case.expected,
                        crate::ExpressionType::SignContext
                            | crate::ExpressionType::SynContext
                            | crate::ExpressionType::SemContext
                            | crate::ExpressionType::PragContext
                    ) {
                        report.push(Diagnostic::new(
                            Severity::Error,
                            "WHEN_CONTEXT_TYPE_MISMATCH",
                            format!(
                                "sign {:?} uses `when` in a non-fragment {:?} context",
                                local.name, case.expected
                            ),
                        ));
                    }
                    if !matches!(
                        &branch.result,
                        Expression::SignFragment(_) | Expression::DimFragment { .. }
                    ) || !branch.belongs.is_empty()
                    {
                        report.push(
                            Diagnostic::new(
                                Severity::Error,
                                "WHEN_NON_FRAGMENT_RESULT",
                                format!(
                                    "sign {:?} `when` branch must return an anonymous context fragment",
                                    local.name
                                ),
                            )
                            .with_sources(vec![DiagnosticSource {
                                owner: local.name.clone(),
                                path: Some(site.to_owned()),
                                location: branch.source,
                            }]),
                        );
                    }
                }
                for category in &branch.belongs {
                    if !registry.has(category) {
                        report.push(Diagnostic::new(
                            Severity::Error,
                            "CASE_UNKNOWN_MEMBERSHIP",
                            format!("sign {:?} case adds unknown trait {category:?}", local.name),
                        ));
                    }
                }
                if let Expression::SignFragment(items) | Expression::DimFragment { items, .. } =
                    &branch.result
                {
                    if let Some(dim) = context_dim(&case.expected) {
                        for item in items {
                            if !item_allowed_in_context(item, dim) {
                                report.push(
                                    Diagnostic::new(
                                        Severity::Error,
                                        "CASE_FRAGMENT_CONTEXT_VIOLATION",
                                        format!(
                                            "sign {:?} places {item:?} outside <{}Context>",
                                            local.name,
                                            dim.keyword()
                                        ),
                                    )
                                    .with_sources(vec![
                                        DiagnosticSource {
                                            owner: local.name.clone(),
                                            path: Some(format!("{}.fragment", dim.keyword())),
                                            location: branch.source,
                                        },
                                    ]),
                                );
                            }
                        }
                    }
                    for item in items {
                        match item {
                            SignItem::TraitMount {
                                name: category,
                                kind: crate::TraitMountKind::Declaration,
                                ..
                            }
                            | SignItem::TraitMount { name: category, .. }
                                if !registry.has(category) =>
                            {
                                report.push(
                                    Diagnostic::new(
                                        Severity::Error,
                                        "CASE_FRAGMENT_UNKNOWN_TRAIT",
                                        format!(
                                            "sign {:?} SignContext fragment references unknown trait {category:?}",
                                            local.name
                                        ),
                                    )
                                    .with_sources(vec![DiagnosticSource {
                                        owner: local.name.clone(),
                                        path: Some("sign.fragment".to_owned()),
                                        location: branch.source,
                                    }]),
                                );
                            }
                            SignItem::SignExpression(expression) => {
                                if let Expression::Case(nested) = &expression.expression {
                                    cases.push((
                                        nested.as_ref(),
                                        nested.expected.clone(),
                                        "context.fragment",
                                    ));
                                }
                            }
                            SignItem::FeatureExpression(expression) => {
                                if let Expression::Case(nested) = &expression.expression {
                                    cases.push((
                                        nested.as_ref(),
                                        crate::ExpressionType::Feature {
                                            dim: expression.dim,
                                            name: expression.name.clone(),
                                        },
                                        "sign.fragment.feature",
                                    ));
                                }
                            }
                            SignItem::RoleExpression(expression) => {
                                if let Expression::Case(nested) = &expression.expression {
                                    cases.push((
                                        nested.as_ref(),
                                        crate::ExpressionType::Role {
                                            name: expression.name.clone(),
                                        },
                                        "sign.fragment.roles",
                                    ));
                                }
                            }
                            SignItem::Realization(realization) => {
                                cases.push((
                                    &realization.expression,
                                    crate::ExpressionType::PhonContext,
                                    "sign.fragment.phon.realization",
                                ));
                            }
                            _ => {}
                        }
                    }
                }
                let mut branch_calls = Vec::new();
                applications(&branch.result, &mut branch_calls);
                owner_calls.extend(branch_calls);
                if let Expression::Case(nested) = &branch.result {
                    cases.push((nested.as_ref(), site_type.clone(), site));
                }
            }
        }
        for call in owner_calls {
            if let crate::SignCallee::Value(SignArgumentValue::Slot(slot)) = &call.callee {
                if !construction::slots_of(&effective)
                    .iter()
                    .any(|p| p.name == *slot)
                {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "APPLICATION_UNKNOWN_SLOT_VARIABLE",
                        format!("sign {:?} has no slot variable {slot:?}", local.name),
                    ));
                }
            }
            let parameters = if let Some(name) = call.callee.named() {
                calls
                    .entry(local.name.clone())
                    .or_default()
                    .push(name.to_owned());
                if let Some(callee) = language.sign_named(name) {
                    Some(construction::parameters_of(
                        &registry.effective_sign(callee),
                    ))
                } else if language.paradigm_named(name).is_some() {
                    Some(paradigm_parameters(language, registry, name).unwrap_or_default())
                } else {
                    report.push(
                        Diagnostic::new(
                            Severity::Error,
                            "APPLICATION_UNKNOWN_SIGN",
                            format!(
                                "sign {:?} calls unknown Sign or Paradigm function {name:?}",
                                local.name
                            ),
                        )
                        .with_sources(vec![DiagnosticSource {
                            owner: local.name.clone(),
                            path: Some("application".to_owned()),
                            location: call.source,
                        }]),
                    );
                    continue;
                }
            } else {
                // The selected Sign, including its residual interface,
                // is known at runtime. Lexical argument reads still validate here.
                None
            };
            let mut supplied = BTreeSet::new();
            for argument in &call.arguments {
                if let SignArgumentValue::Slot(slot) = &argument.value {
                    if !local_parameters
                        .iter()
                        .any(|parameter| &parameter.name == slot)
                    {
                        report.push(Diagnostic::new(
                            Severity::Error,
                            "APPLICATION_UNKNOWN_SLOT_VARIABLE",
                            format!("sign {:?} has no slot variable {slot:?}", local.name),
                        ));
                    }
                }
                let name = match &argument.name {
                    Some(name) => Some(name.as_str()),
                    None if parameters.as_ref().is_some_and(|p| p.len() == 1) => {
                        Some(parameters.as_ref().unwrap()[0].name.as_str())
                    }
                    None if parameters.is_none() => None,
                    None => {
                        report.push(Diagnostic::new(
                            Severity::Error,
                            "APPLICATION_POSITIONAL_ARITY",
                            format!(
                                "callable {:?} has {} parameters; positional shorthand is invalid",
                                call.callee,
                                parameters.as_ref().map_or(0, Vec::len)
                            ),
                        ));
                        None
                    }
                };
                if let Some(name) = name {
                    if parameters.as_ref().is_some_and(|parameters| {
                        !parameters.iter().any(|parameter| parameter.name == name)
                    }) {
                        report.push(Diagnostic::new(
                            Severity::Error,
                            "APPLICATION_UNKNOWN_PARAMETER",
                            format!("callable {:?} has no parameter {name:?}", call.callee),
                        ));
                    } else if !supplied.insert(name.to_owned()) {
                        report.push(Diagnostic::new(
                            Severity::Error,
                            "APPLICATION_DUPLICATE_PARAMETER",
                            format!("callable {:?} receives {name:?} twice", call.callee),
                        ));
                    }
                }
            }
        }
    }

    // Paradigm membership is a horizontal callable edge. Include it in the
    // same cycle graph as Sign applications so `A -> P -> A` cannot recurse
    // merely because one hop crosses entity kinds.
    for paradigm in &language.paradigms {
        for branch in &paradigm.selector.branches {
            let Expression::SignApplication(application) = &branch.result else {
                continue;
            };
            let mut member_calls = Vec::new();
            application_and_nested(application, &mut member_calls);
            calls.entry(paradigm.name.clone()).or_default().extend(
                member_calls
                    .into_iter()
                    .filter_map(|call| call.callee.named().map(str::to_owned)),
            );
        }
    }

    fn visit(
        node: &str,
        calls: &BTreeMap<String, Vec<String>>,
        active: &mut Vec<String>,
        done: &mut BTreeSet<String>,
    ) -> Option<Vec<String>> {
        if let Some(index) = active.iter().position(|candidate| candidate == node) {
            let mut cycle = active[index..].to_vec();
            cycle.push(node.to_owned());
            return Some(cycle);
        }
        if done.contains(node) {
            return None;
        }
        active.push(node.to_owned());
        for callee in calls.get(node).into_iter().flatten() {
            if let Some(cycle) = visit(callee, calls, active, done) {
                return Some(cycle);
            }
        }
        active.pop();
        done.insert(node.to_owned());
        None
    }
    let mut done = BTreeSet::new();
    for node in calls.keys() {
        if let Some(cycle) = visit(node, &calls, &mut Vec::new(), &mut done) {
            report.push(Diagnostic::new(
                Severity::Error,
                "APPLICATION_CYCLE",
                format!("Sign application cycle: {}", cycle.join(" -> ")),
            ));
            break;
        }
    }
}
