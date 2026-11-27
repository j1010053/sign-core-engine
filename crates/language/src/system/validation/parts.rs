//! Validation of public, statically named phon material interfaces.
use crate::diagnostic::{Diagnostic, DiagnosticSource, Severity, ValidationReport};
use crate::ontology::OntologyRegistry;
use crate::phon_parts::{part_name_valid, PhonPartRef};
use crate::reference::{self, Subject};
use crate::{Dim, Expression, Language, SignDef, SignItem};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn validate(
    language: &Language,
    externals: &[&Language],
    registry: &OntologyRegistry,
    report: &mut ValidationReport,
) {
    let mut views: Vec<_> = language
        .signs
        .iter()
        .map(|sign| (registry.effective_sign(sign), false))
        .collect();
    for definition in &language.traits {
        let mut view =
            super::trait_validation_view(language, externals, registry, &definition.name);
        let local =
            crate::compile::trait_view(language, externals, &definition.name).unwrap_or_default();
        // Automatically included global sound rules run after phrase assembly;
        // they are not the producer's local cophonology.
        view.items.retain(|item| match item {
            SignItem::Rule(rule) | SignItem::FeatureRule(rule) if rule.dim == Dim::Phon => local.iter().any(|item|
                matches!(item, SignItem::Rule(value) | SignItem::FeatureRule(value) if value.id == rule.id)),
            _ => true,
        });
        views.push((view, true));
    }
    for (view, abstract_) in views {
        let interface = names(&view.items);
        let context = Context {
            language,
            externals,
            registry,
            view: &view,
            interface: &interface,
        };
        check_items(&context, &view.items, false, report);
        if !abstract_ {
            let mut definitions = BTreeSet::new();
            visit(&view.items, &mut |item| {
                if let SignItem::PhonPart(part) = item {
                    if part.template.is_some() {
                        definitions.insert(part.name.clone());
                    }
                }
            });
            for part in interface.difference(&definitions) {
                push(
                    report,
                    &view,
                    "PHON_PART_UNBOUND",
                    format!("required part {part:?} has no definition"),
                );
            }
        }
        check_cycles(&view, &view.items, report);
    }
}

fn names(items: &[SignItem]) -> BTreeSet<String> {
    items
        .iter()
        .filter_map(|item| match item {
            SignItem::PhonPart(part) => Some(part.name.clone()),
            _ => None,
        })
        .collect()
}

struct Context<'a> {
    language: &'a Language,
    externals: &'a [&'a Language],
    registry: &'a OntologyRegistry,
    view: &'a SignDef,
    interface: &'a BTreeSet<String>,
}

fn push(
    report: &mut ValidationReport,
    view: &SignDef,
    code: &'static str,
    message: impl Into<String>,
) {
    report.push(Diagnostic::new(
        Severity::Error,
        code,
        format!("{}: {}", view.name, message.into()),
    ));
}

fn check_ref(context: &Context<'_>, value: &str, report: &mut ValidationReport) {
    let part = match PhonPartRef::parse(value) {
        Ok(part) => part,
        Err(error) => {
            push(report, context.view, error.code, error.message);
            return;
        }
    };
    let available = match &part.subject {
        Subject::SelfSign => context.interface.clone(),
        Subject::Slot(name) => {
            let category = context.view.items.iter().find_map(|item| match item {
                SignItem::Slot(slot) if slot.name == *name => slot.constraint.category(),
                _ => None,
            });
            let Some(category) = category else {
                push(
                    report,
                    context.view,
                    "PHON_PART_INTERFACE_MISMATCH",
                    format!("{value}: slot must have a typed part interface"),
                );
                return;
            };
            let category = std::iter::once(context.language)
                .chain(context.externals.iter().copied())
                .flat_map(|language| &language.traits)
                .find(|definition| format!("{}#validation", definition.name) == context.view.name)
                .and_then(|definition| {
                    definition
                        .type_params
                        .iter()
                        .find(|param| param.name == category)
                })
                .and_then(|param| param.bound.as_deref())
                .unwrap_or(category);
            let sign = std::iter::once(context.language)
                .chain(context.externals.iter().copied())
                .find_map(|language| language.sign_named(category));
            let view = sign
                .map(|sign| context.registry.effective_sign(sign))
                .unwrap_or_else(|| {
                    super::trait_validation_view(
                        context.language,
                        context.externals,
                        context.registry,
                        category,
                    )
                });
            names(&view.items)
        }
        Subject::Binding(_) => BTreeSet::new(),
    };
    if !available.contains(&part.part) {
        push(
            report,
            context.view,
            "PHON_PART_INTERFACE_MISMATCH",
            format!("{value}: type does not publish {:?}", part.part),
        );
    }
}

fn check_template(context: &Context<'_>, template: &str, report: &mut ValidationReport) {
    if let Err(message) = super::template_references(template) {
        push(report, context.view, "PHON_PART_INVALID_SELECTOR", message);
    }
    for found in reference::scan_phon_interpolations(template) {
        if found.inner.contains('[') {
            check_ref(context, &found.inner, report);
        } else if let Some(slot) = found.slot() {
            if !context
                .view
                .items
                .iter()
                .any(|item| matches!(item, SignItem::Slot(value) if value.name == slot))
            {
                push(
                    report,
                    context.view,
                    "PHON_PART_INTERFACE_MISMATCH",
                    format!("unknown slot {slot:?}"),
                );
            }
        }
    }
}

fn check_items(
    context: &Context<'_>,
    items: &[SignItem],
    fragment: bool,
    report: &mut ValidationReport,
) {
    for item in items {
        match item {
            SignItem::PhonPart(part) => {
                if !part_name_valid(&part.name) {
                    push(
                        report,
                        context.view,
                        "PHON_PART_INVALID_SELECTOR",
                        &part.name,
                    );
                }
                if fragment && !context.interface.contains(&part.name) {
                    push(
                        report,
                        context.view,
                        "PHON_PART_INTERFACE_MISMATCH",
                        format!("declare {:?} outside the branch", part.name),
                    );
                }
                if let Some(template) = &part.template {
                    if !(template.starts_with('/')
                        && template.ends_with('/')
                        && template.len() >= 2)
                    {
                        push(
                            report,
                            context.view,
                            "PHON_PART_INVALID_TEMPLATE",
                            "a part definition requires /…/",
                        );
                    }
                    check_template(context, template, report);
                }
            }
            SignItem::Def(def) if def.path == "phon" => {
                // Ordinary lexical signs remain on their established validation path.
                if !context.interface.is_empty() || def.value.contains('[') {
                    check_template(context, &def.value, report);
                }
            }
            SignItem::Rule(rule) | SignItem::FeatureRule(rule)
                if rule.dim == Dim::Phon && !context.interface.is_empty() =>
            {
                report.push(
                    Diagnostic::new(
                        Severity::Error,
                        "PHON_PART_RULE_SCOPE_UNDEFINED",
                        format!(
                            "{} publishes parts and has a whole-Sign phon rule",
                            context.view.name
                        ),
                    )
                    .with_sources(vec![DiagnosticSource {
                        owner: context.view.name.clone(),
                        path: Some("phon".into()),
                        location: rule.source,
                    }]),
                );
            }
            SignItem::Realization(_) if !context.interface.is_empty() => push(
                report,
                context.view,
                "PHON_PART_RULE_SCOPE_UNDEFINED",
                "parts and whole-Sign realization cannot share an owner",
            ),
            SignItem::SignExpression(expression) => {
                check_expression(context, &expression.expression, report)
            }
            SignItem::Realization(realization) => {
                for branch in &realization.expression.branches {
                    check_expression(context, &branch.result, report);
                }
            }
            SignItem::Constraint(constraint) => {
                for operand in [&constraint.left, &constraint.right] {
                    if operand.contains('[') {
                        if constraint.predicate == crate::ConstraintPredicate::Equal {
                            push(
                                report,
                                context.view,
                                "PHON_PART_WRONG_CONTEXT",
                                "equal requires features, not phon materials",
                            );
                        }
                        check_ref(context, operand, report);
                    }
                }
            }
            _ => {}
        }
    }
}

fn check_expression(context: &Context<'_>, expression: &Expression, report: &mut ValidationReport) {
    match expression {
        Expression::Case(case) => {
            for branch in &case.branches {
                check_expression(context, &branch.result, report);
            }
        }
        Expression::SignFragment(items) | Expression::DimFragment { items, .. } => {
            let mut view = context.view.clone();
            view.items.extend(items.iter().cloned());
            let nested = Context {
                view: &view,
                ..*context
            };
            check_items(&nested, items, true, report);
            check_cycles(&view, &view.items, report);
        }
        Expression::PhonTemplate(template) => check_template(context, template, report),
        _ => {}
    }
}

fn visit(items: &[SignItem], action: &mut impl FnMut(&SignItem)) {
    fn expression(value: &Expression, action: &mut impl FnMut(&SignItem)) {
        match value {
            Expression::Case(case) => {
                for branch in &case.branches {
                    expression(&branch.result, action);
                }
            }
            Expression::SignFragment(items) | Expression::DimFragment { items, .. } => {
                visit(items, action)
            }
            _ => {}
        }
    }
    for item in items {
        action(item);
        if let SignItem::SignExpression(value) = item {
            expression(&value.expression, action);
        }
    }
}

fn check_cycles(view: &SignDef, items: &[SignItem], report: &mut ValidationReport) {
    let mut graph = BTreeMap::new();
    for item in items {
        if let SignItem::PhonPart(part) = item {
            if let Some(template) = &part.template {
                graph.insert(
                    part.name.clone(),
                    reference::scan_phon_interpolations(template)
                        .into_iter()
                        .filter(|reference| reference.subject == Ok(Subject::SelfSign))
                        .filter_map(|reference| reference.part)
                        .collect::<Vec<_>>(),
                );
            }
        }
    }
    fn cyclic(
        name: &str,
        graph: &BTreeMap<String, Vec<String>>,
        active: &mut Vec<String>,
        done: &mut BTreeSet<String>,
    ) -> Option<Vec<String>> {
        if active.iter().any(|value| value == name) {
            let mut path = active.clone();
            path.push(name.to_owned());
            return Some(path);
        }
        if done.contains(name) {
            return None;
        }
        active.push(name.to_owned());
        for child in graph.get(name).into_iter().flatten() {
            if let Some(path) = cyclic(child, graph, active, done) {
                return Some(path);
            }
        }
        active.pop();
        done.insert(name.to_owned());
        None
    }
    let mut done = BTreeSet::new();
    for name in graph.keys() {
        if let Some(path) = cyclic(name, &graph, &mut Vec::new(), &mut done) {
            push(report, view, "PHON_PART_CYCLE", path.join(" -> "));
            break;
        }
    }
}
