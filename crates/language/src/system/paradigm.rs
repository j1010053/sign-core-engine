//! Debug this module with `CONLANG_LOG=language::system::paradigm=debug`; logs go to the host subscriber.
//! Paradigm member contracts and identity-preserving first-match evaluation.
//! Slot binding and frozen autofill orchestration remain in the Sign runtime.

use super::bundle::pattern_covers;
use super::{
    CaseRecord, CompiledSystem, DerivationContext, ParadigmCaseRecord, SignEvaluation,
    SignExpressionEvaluation, SignValue, SystemError, UnitRuleRecord,
};
use crate::diagnostic::{Diagnostic, DiagnosticSource, Severity, SourceLocation, ValidationReport};
use crate::ontology::OntologyRegistry;
use crate::{
    construction, CaseCondition, CaseSelection, Dim, Expression, Language, SignApplication,
    SignArgument, SignDef, SignId, SignItem,
};
use std::collections::{BTreeMap, BTreeSet};

struct ParadigmHost<'a> {
    system: &'a CompiledSystem,
    current: &'a SignValue,
    name: &'a str,
    forwarded: &'a [SignArgument],
    stack: &'a [String],
    traces: &'a [ParadigmCaseRecord],
    cases: &'a mut Vec<CaseRecord>,
    rules: &'a mut Vec<UnitRuleRecord>,
    member_cases: Vec<CaseRecord>,
}

impl crate::case_eval::CaseHost for ParadigmHost<'_> {
    type Value = SignValue;
    type Error = SystemError;
    fn matches(
        &self,
        case: &crate::TypedCase,
        condition: &CaseCondition,
    ) -> Result<crate::case_eval::CaseMatch, SystemError> {
        self.system
            .case_condition_matches(self.current, case, condition)
    }
    fn base(&self) -> Result<SignValue, SystemError> {
        Err(self.invalid(format!(
            "paradigm {:?} selected no branch (a final base is required)",
            self.name
        )))
    }
    fn leaf(
        &mut self,
        expression: &Expression,
    ) -> Result<crate::case_eval::BranchValue<SignValue>, SystemError> {
        let Expression::SignApplication(application) = expression else {
            return Err(self.invalid(format!(
                "paradigm {:?} branch does not return a Sign application",
                self.name
            )));
        };
        // Forward arguments only to the selected member, retaining its identity.
        let mut selected = application.clone();
        selected.arguments.extend(self.forwarded.iter().cloned());
        self.system
            .apply_sign_application(
                self.current,
                &selected,
                self.stack,
                self.rules,
                &mut self.member_cases,
            )
            .map(Into::into)
    }
    fn invalid(&self, message: String) -> SystemError {
        SystemError::InvalidSignExpression(message)
    }
    fn record(&mut self, _case: &crate::TypedCase, event: crate::case_eval::CaseEvent) {
        let mut record = CaseRecord::from(event);
        record.paradigm = Some(self.traces[event.branch].clone());
        self.cases.push(record);
        if event.matched {
            self.cases.append(&mut self.member_cases);
        }
    }
}

fn residual_application_parameters(
    language: &Language,
    registry: &OntologyRegistry,
    application: &SignApplication,
) -> Option<Vec<crate::SignParameter>> {
    let sign = language.sign_named(application.callee.named()?)?;
    let parameters = construction::parameters_of(&registry.effective_sign(sign));
    let mut supplied = BTreeSet::new();
    for argument in &application.arguments {
        let name = match &argument.name {
            Some(name) => name.as_str(),
            None if parameters.len() == 1 => parameters[0].name.as_str(),
            None => return None,
        };
        if !parameters.iter().any(|parameter| parameter.name == name)
            || !supplied.insert(name.to_owned())
        {
            return None;
        }
    }
    Some(
        parameters
            .into_iter()
            .filter(|parameter| !supplied.contains(&parameter.name))
            .collect(),
    )
}

/// Public parameters of a Paradigm are the residual parameters shared by
/// every possible member application. This makes argument checking stable
/// before the runtime bundle is known and permits ordinary partial
/// application after selection.
pub(super) fn paradigm_parameters(
    language: &Language,
    registry: &OntologyRegistry,
    name: &str,
) -> Option<Vec<crate::SignParameter>> {
    let paradigm = language.paradigm_named(name)?;
    let mut common: Option<Vec<crate::SignParameter>> = None;
    for branch in &paradigm.selector.branches {
        let Expression::SignApplication(application) = &branch.result else {
            return None;
        };
        let residual = residual_application_parameters(language, registry, application)?;
        if common
            .as_ref()
            .is_some_and(|expected| expected != &residual)
        {
            return None;
        }
        common.get_or_insert(residual);
    }
    common
}

pub(super) fn validate_paradigms(
    language: &Language,
    registry: &OntologyRegistry,
    report: &mut ValidationReport,
) {
    conlang_observability::trace_entry!("language::system::paradigm", "validate_paradigms");
    let mut names = BTreeSet::new();
    for paradigm in &language.paradigms {
        if !names.insert(&paradigm.name) {
            report.push(Diagnostic::new(
                Severity::Error,
                "PARADIGM_DUPLICATE",
                format!("duplicate paradigm {:?}", paradigm.name),
            ));
        }
        if language.sign_named(&paradigm.name).is_some() {
            report.push(Diagnostic::new(
                Severity::Error,
                "CALLABLE_NAME_COLLISION",
                format!(
                    "name {:?} denotes both a Sign and a Paradigm; `name(...)` would be ambiguous",
                    paradigm.name
                ),
            ));
        }

        let selector = &paradigm.selector;
        if selector.selection != CaseSelection::FirstMatch
            || selector.scrutinee.is_some()
            || selector.match_features.is_empty()
            || selector.expected != crate::ExpressionType::SignContext
        {
            report.push(Diagnostic::new(
                Severity::Error,
                "PARADIGM_SELECTOR_INVALID",
                format!(
                    "paradigm {:?} must use one `case [feature, ...]:` selector",
                    paradigm.name
                ),
            ));
        }

        let has_final_base = selector.branches.last().is_some_and(|branch| {
            matches!(branch.condition, CaseCondition::Base)
                && matches!(branch.result, Expression::SignApplication(_))
        });
        if !has_final_base {
            report.push(Diagnostic::new(
                Severity::Error,
                "PARADIGM_BASE_REQUIRED",
                format!(
                    "paradigm {:?} requires a final non-empty `base: sign()` branch",
                    paradigm.name
                ),
            ));
        }

        let mut feature_domains = BTreeMap::<String, Vec<String>>::new();
        let mut prior_patterns = Vec::<Vec<Option<String>>>::new();
        let mut common_parameters: Option<Vec<crate::SignParameter>> = None;
        for branch in &selector.branches {
            if !branch.belongs.is_empty() {
                report.push(Diagnostic::new(
                    Severity::Error,
                    "PARADIGM_BELONGS_NOT_ALLOWED",
                    format!(
                        "paradigm {:?} is a horizontal selector and cannot own `belongs` links",
                        paradigm.name
                    ),
                ));
            }
            let Expression::SignApplication(application) = &branch.result else {
                report.push(
                    Diagnostic::new(
                        Severity::Error,
                        "PARADIGM_RESULT_NOT_SIGN_APPLICATION",
                        format!(
                            "paradigm {:?} branch must return an explicit Sign application",
                            paradigm.name
                        ),
                    )
                    .with_sources(vec![DiagnosticSource {
                        owner: paradigm.name.clone(),
                        path: Some("paradigm.case".to_owned()),
                        location: branch.source,
                    }]),
                );
                continue;
            };
            let Some(member) = application
                .callee
                .named()
                .and_then(|name| language.sign_named(name))
            else {
                report.push(
                    Diagnostic::new(
                        Severity::Error,
                        "PARADIGM_UNKNOWN_MEMBER_SIGN",
                        format!(
                            "paradigm {:?} selects unknown Sign {:?}; Paradigm members cannot be other Paradigms",
                            paradigm.name, application.callee
                        ),
                    )
                    .with_sources(vec![DiagnosticSource {
                        owner: paradigm.name.clone(),
                        path: Some("paradigm.case".to_owned()),
                        location: application.source,
                    }]),
                );
                continue;
            };
            if let Some(parameters) =
                residual_application_parameters(language, registry, application)
            {
                if let Some(expected) = &common_parameters {
                    if expected != &parameters {
                        report.push(Diagnostic::new(
                            Severity::Error,
                            "PARADIGM_MEMBER_SIGNATURE_MISMATCH",
                            format!(
                                "paradigm {:?} member {:?} has residual parameters {:?}, expected {:?}",
                                paradigm.name, application.callee, parameters, expected
                            ),
                        ));
                    }
                } else {
                    common_parameters = Some(parameters);
                }
            } else {
                report.push(Diagnostic::new(
                    Severity::Error,
                    "PARADIGM_MEMBER_ARGUMENT_INVALID",
                    format!(
                        "paradigm {:?} has invalid pre-applied arguments for member {:?}",
                        paradigm.name, application.callee
                    ),
                ));
            }

            let effective = registry.effective_sign(member);
            for feature in &selector.match_features {
                let Some((dim_name, name)) = feature.split_once('.') else {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "PARADIGM_FEATURE_PATH_INVALID",
                        format!(
                            "paradigm {:?} match feature {:?} must be `syn.name`, `sem.name`, or `prag.name`",
                            paradigm.name, feature
                        ),
                    ));
                    continue;
                };
                let Some(dim) = Dim::parse(dim_name).filter(|dim| *dim != Dim::Phon) else {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "PARADIGM_FEATURE_DIMENSION_INVALID",
                        format!(
                            "paradigm {:?} cannot match feature {:?}; only syn/sem/prag typed features are selectable",
                            paradigm.name, feature
                        ),
                    ));
                    continue;
                };
                let declaration = effective.items.iter().rev().find_map(|item| match item {
                    SignItem::FeatureDecl(declaration)
                        if declaration.dim == dim && declaration.name == name =>
                    {
                        Some(declaration)
                    }
                    _ => None,
                });
                let Some(declaration) = declaration else {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "PARADIGM_MEMBER_FEATURE_MISSING",
                        format!(
                            "paradigm {:?} member {:?} does not declare match feature {:?}",
                            paradigm.name, application.callee, feature
                        ),
                    ));
                    continue;
                };
                if let Some(expected) = feature_domains.get(feature) {
                    if expected != &declaration.values {
                        report.push(Diagnostic::new(
                            Severity::Error,
                            "PARADIGM_FEATURE_DOMAIN_MISMATCH",
                            format!(
                                "paradigm {:?} members disagree on domain of {:?}",
                                paradigm.name, feature
                            ),
                        ));
                    }
                } else {
                    feature_domains.insert(feature.clone(), declaration.values.clone());
                }
            }

            if let CaseCondition::Bundle(pattern) = &branch.condition {
                for (feature, expected_value) in selector.match_features.iter().zip(pattern) {
                    let Some(expected_value) = expected_value else {
                        continue;
                    };
                    let Some((dim_name, name)) = feature.split_once('.') else {
                        continue;
                    };
                    let Some(dim) = Dim::parse(dim_name) else {
                        continue;
                    };
                    let selected_values =
                        effective.items.iter().rev().find_map(|item| match item {
                            SignItem::FeatureValue(value)
                                if value.dim == dim && value.name == name =>
                            {
                                Some(&value.values)
                            }
                            _ => None,
                        });
                    if let Some(values) = selected_values {
                        if !values.contains(expected_value) {
                            report.push(
                                Diagnostic::new(
                                    Severity::Error,
                                    "PARADIGM_MEMBER_PATTERN_CONFLICT",
                                    format!(
                                        "paradigm {:?} row selects {:?} for {:?}, but member {:?} permits {:?}",
                                        paradigm.name,
                                        expected_value,
                                        feature,
                                        application.callee,
                                        values
                                    ),
                                )
                                .with_sources(vec![DiagnosticSource {
                                    owner: paradigm.name.clone(),
                                    path: Some("paradigm.case".to_owned()),
                                    location: branch.source,
                                }]),
                            );
                        }
                    }
                }
                if prior_patterns
                    .iter()
                    .any(|prior| pattern_covers(prior, pattern))
                {
                    report.push(Diagnostic::new(
                        Severity::Warning,
                        "PARADIGM_BRANCH_SHADOWED",
                        format!(
                            "paradigm {:?} has a bundle row shadowed by an earlier row",
                            paradigm.name
                        ),
                    ));
                }
                prior_patterns.push(pattern.clone());
            }
        }

        for branch in &selector.branches {
            let CaseCondition::Bundle(pattern) = &branch.condition else {
                continue;
            };
            for (feature, value) in selector.match_features.iter().zip(pattern) {
                let Some(value) = value else { continue };
                if feature_domains
                    .get(feature)
                    .is_some_and(|domain| !domain.contains(value))
                {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "PARADIGM_VALUE_OUT_OF_DOMAIN",
                        format!(
                            "paradigm {:?} value {:?} is outside the domain of {:?}",
                            paradigm.name, value, feature
                        ),
                    ));
                }
            }
        }
    }
}

impl CompiledSystem {
    pub(super) fn apply_paradigm_application(
        &self,
        current: &SignValue,
        paradigm: &crate::ParadigmDef,
        application: &SignApplication,
        stack: &[String],
        rules: &mut Vec<UnitRuleRecord>,
        cases: &mut Vec<CaseRecord>,
    ) -> Result<SignValue, SystemError> {
        conlang_observability::trace_entry!(
            "language::system::paradigm",
            "apply_paradigm_application"
        );
        let parameters =
            paradigm_parameters(&self.effective_language, &self.ontology, &paradigm.name)
                .ok_or_else(|| {
                    SystemError::InvalidSignExpression(format!(
                        "paradigm {:?} has no coherent callable interface",
                        paradigm.name
                    ))
                })?;
        let mut supplied = BTreeSet::new();
        let mut forwarded = Vec::with_capacity(application.arguments.len());
        for argument in &application.arguments {
            let name = match &argument.name {
                Some(name) => name.clone(),
                None if parameters.len() == 1 => parameters[0].name.clone(),
                None => {
                    return Err(SystemError::InvalidSignExpression(format!(
                        "positional shorthand for paradigm {:?} requires exactly one residual slot",
                        paradigm.name
                    )))
                }
            };
            if !parameters.iter().any(|parameter| parameter.name == name) {
                return Err(SystemError::InvalidSignExpression(format!(
                    "unknown argument {name:?} for paradigm {:?}",
                    paradigm.name
                )));
            }
            if !supplied.insert(name.clone()) {
                return Err(SystemError::InvalidSignExpression(format!(
                    "argument {name:?} is supplied more than once"
                )));
            }
            forwarded.push(SignArgument {
                name: Some(name),
                value: argument.value.clone(),
            });
        }

        let mut next_stack = stack.to_vec();
        next_stack.push(paradigm.name.clone());
        let traces = paradigm
            .selector
            .branches
            .iter()
            .map(|branch| {
                let Expression::SignApplication(application) = &branch.result else {
                    return Err(SystemError::InvalidSignExpression(format!(
                        "paradigm {:?} branch does not return a Sign application",
                        paradigm.name
                    )));
                };
                let member = self
                    .effective_language
                    .sign_named(application.callee.named().ok_or_else(|| {
                        SystemError::InvalidSignExpression(
                            "paradigm member must be a named Sign application".to_owned(),
                        )
                    })?)
                    .ok_or_else(|| SystemError::UnknownSign(application.callee.to_string()))?;
                Ok(ParadigmCaseRecord {
                    paradigm_id: paradigm.id.clone(),
                    paradigm: paradigm.name.clone(),
                    member_sign_id: member.id.clone(),
                    member: member.name.clone(),
                })
            })
            .collect::<Result<Vec<_>, SystemError>>()?;
        let mut staged_cases = Vec::new();
        let mut staged_rules = Vec::new();
        let result = crate::case_eval::evaluate(
            &paradigm.selector,
            &mut ParadigmHost {
                system: self,
                current,
                name: &paradigm.name,
                forwarded: &forwarded,
                stack: &next_stack,
                traces: &traces,
                cases: &mut staged_cases,
                rules: &mut staged_rules,
                member_cases: Vec::new(),
            },
        )?;
        cases.extend(staged_cases);
        rules.extend(staged_rules);
        Ok(result.value)
    }

    /// Evaluate a named V3 Paradigm against an explicit frozen feature
    /// bundle. The returned value is always the selected member Sign (and
    /// therefore exposes that member's [`SignId`]), never a synthetic Sign
    /// standing for the Paradigm.
    pub fn evaluate_paradigm(
        &self,
        name: &str,
        context: &DerivationContext,
    ) -> Result<SignExpressionEvaluation, SystemError> {
        conlang_observability::trace_entry!("language::system::paradigm", "evaluate_paradigm");
        let name = self
            .package_scope
            .external_name(
                name,
                crate::library::LibraryExportKind::Paradigm,
                &self.language,
            )
            .map_err(SystemError::InvalidSignExpression)?;
        let paradigm = self
            .effective_language
            .paradigm_named(&name)
            .ok_or_else(|| {
                SystemError::InvalidSignExpression(format!("unknown paradigm {name:?}"))
            })?
            .clone();
        let mut items = Vec::new();
        for path in &paradigm.selector.match_features {
            let (dim_name, feature) = path.split_once('.').ok_or_else(|| {
                SystemError::InvalidSignExpression(format!(
                    "invalid paradigm match feature {path:?}"
                ))
            })?;
            let dim = Dim::parse(dim_name).ok_or_else(|| {
                SystemError::InvalidSignExpression(format!(
                    "invalid paradigm feature dimension {dim_name:?}"
                ))
            })?;
            let declaration =
                paradigm
                    .selector
                    .branches
                    .iter()
                    .find_map(|branch| match &branch.result {
                        Expression::SignApplication(application) => application
                            .callee
                            .named()
                            .and_then(|name| self.effective_language.sign_named(name))
                            .map(|sign| self.ontology.effective_sign(sign))
                            .and_then(|sign| {
                                sign.body.content.items.into_iter().rev().find_map(
                                    |item| match item {
                                        SignItem::FeatureDecl(declaration)
                                            if declaration.dim == dim
                                                && declaration.name == feature =>
                                        {
                                            Some(declaration)
                                        }
                                        _ => None,
                                    },
                                )
                            }),
                        _ => None,
                    })
                    .ok_or_else(|| SystemError::UndeclaredDerivationFeature {
                        dim,
                        name: feature.to_owned(),
                    })?;
            if let Some(value) = context.features().get(&(dim, feature.to_owned())) {
                if !declaration.values.contains(value) {
                    return Err(SystemError::DerivationFeatureOutOfDomain {
                        dim,
                        name: feature.to_owned(),
                        value: value.clone(),
                        domain: declaration.values.join(", "),
                    });
                }
                items.push(SignItem::FeatureValue(crate::FeatureValue {
                    dim,
                    name: feature.to_owned(),
                    values: vec![value.clone()],
                    source: SourceLocation::unknown(),
                }));
            }
            items.push(SignItem::FeatureDecl(declaration));
        }
        let probe = SignDef {
            exported: false,
            id: SignId::synthetic(),
            name: format!("$paradigm_probe.{name}"),
            body: (items).into(),
        };
        let current = SignValue::Stored(SignEvaluation {
            sign: probe.clone(),
            records: Vec::new(),
            source_sign: probe,
            context: context.clone(),
        });
        let application = SignApplication {
            callee: name.to_owned().into(),
            arguments: Vec::new(),
            source: SourceLocation::unknown(),
        };
        let mut rules = Vec::new();
        let mut cases = Vec::new();
        let value =
            self.apply_sign_application(&current, &application, &[], &mut rules, &mut cases)?;
        Ok(SignExpressionEvaluation { value, cases })
    }
}
