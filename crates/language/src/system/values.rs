//! Calling an already selected Sign never re-enters its selecting Paradigm.
use super::*;
use crate::SignCallee;

impl CompiledSystem {
    /// Materialize the selected value for occurrence/phon consumers without
    /// changing its identity or selecting its source expression again.
    pub(super) fn evaluated_value_token(
        &self,
        value: SignValue,
    ) -> Result<EvaluatedToken, SystemError> {
        let token = match value {
            SignValue::Applied(token) => token,
            SignValue::Stored(evaluation) => construction::token_from_evaluated_sign(
                &self.effective_language,
                &self.ontology,
                &evaluation.source_sign,
                &evaluation.sign,
            )?,
        };
        let token = if token.resolved_form.is_none()
            && crate::phon_parts::needs_material(&token.rule_sign)
        {
            self.finalize_part_occurrences(token, &[], &mut Vec::new(), &mut Vec::new(), true)?
        } else {
            token
        };
        Ok(EvaluatedToken::already_evaluated(token))
    }

    fn value_from_bound(&self, filler: &BoundFiller) -> SignValue {
        match filler {
            BoundFiller::Derived(token) => SignValue::Applied((**token).clone()),
            BoundFiller::Owned {
                committed, base, ..
            } => SignValue::Stored(SignEvaluation {
                sign: committed.clone(),
                source_sign: base.clone(),
                context: DerivationContext::new(),
                records: Vec::new(),
            }),
        }
    }

    /// Resolve an argument against the caller, not against the called value.
    pub(super) fn argument_value(
        &self,
        current: &SignValue,
        argument: &SignArgumentValue,
        stack: &[String],
        rules: &mut Vec<UnitRuleRecord>,
        cases: &mut Vec<CaseRecord>,
    ) -> Result<Option<SignValue>, SystemError> {
        match argument {
            SignArgumentValue::SelfSign => Ok(Some(current.clone())),
            SignArgumentValue::Application(call) => self
                .apply_sign_application(current, call, stack, rules, cases)
                .map(Some),
            SignArgumentValue::Slot(slot) => {
                if let SignValue::Applied(token) = current {
                    if let Some((_, bound)) =
                        token.bound_fillers().iter().find(|(name, _)| name == slot)
                    {
                        return Ok(Some(self.value_from_bound(bound)));
                    }
                    if construction::slots_of(&token.rule_sign)
                        .iter()
                        .any(|s| s.name == *slot)
                        || token.residual_slots().iter().any(|s| s.name == *slot)
                    {
                        return Ok(None);
                    }
                } else if let SignValue::Stored(evaluation) = current {
                    if construction::slots_of(&evaluation.sign)
                        .iter()
                        .any(|s| s.name == *slot)
                    {
                        return Ok(None);
                    }
                }
                Err(SystemError::InvalidSignExpression(format!(
                    "unknown slot variable {slot:?}"
                )))
            }
        }
    }

    pub(super) fn apply_value_application(
        &self,
        current: &SignValue,
        application: &SignApplication,
        stack: &[String],
        rules: &mut Vec<UnitRuleRecord>,
        cases: &mut Vec<CaseRecord>,
    ) -> Result<SignValue, SystemError> {
        let SignCallee::Value(target) = &application.callee else {
            unreachable!()
        };
        let target = self
            .argument_value(current, target, stack, rules, cases)?
            .ok_or_else(|| {
                SystemError::InvalidSignExpression(format!(
                    "cannot call {}: the Sign value is not bound",
                    application.callee
                ))
            })?;
        let parameters = target.residual_parameters();
        let mut bound = Vec::new();
        let mut aliases = Vec::new();
        let mut supplied = BTreeSet::new();
        for argument in &application.arguments {
            let name = match &argument.name {
                Some(name) => name.clone(),
                None if parameters.len() == 1 => parameters[0].name.clone(),
                None => {
                    return Err(SystemError::InvalidSignExpression(
                        "positional value application requires exactly one residual parameter"
                            .to_owned(),
                    ))
                }
            };
            if !supplied.insert(name.clone()) {
                return Err(CxgError::DuplicateFill(name).into());
            }
            if !parameters.iter().any(|parameter| parameter.name == name) {
                return Err(SystemError::InvalidSignExpression(format!(
                    "argument {name:?} is unknown or already bound on {}",
                    application.callee
                )));
            }
            match self.argument_value(current, &argument.value, stack, rules, cases)? {
                Some(value) => bound.push((name, self.bound_filler_from_value(&value)?)),
                None => {
                    let SignArgumentValue::Slot(slot) = &argument.value else {
                        unreachable!()
                    };
                    aliases.push((name, slot.clone()));
                }
            }
        }
        self.apply_bound_arguments(&target, &bound, &aliases, stack, rules, cases)
    }

    pub(super) fn apply_bound_arguments(
        &self,
        value: &SignValue,
        additional: &[(String, BoundFiller)],
        aliases: &[(String, String)],
        stack: &[String],
        rules: &mut Vec<UnitRuleRecord>,
        cases: &mut Vec<CaseRecord>,
    ) -> Result<SignValue, SystemError> {
        let parameters = value.residual_parameters();
        let mut supplied = BTreeSet::new();
        for name in additional
            .iter()
            .map(|(name, _)| name)
            .chain(aliases.iter().map(|(name, _)| name))
        {
            if !supplied.insert(name) {
                return Err(CxgError::DuplicateFill(name.clone()).into());
            }
            if !parameters.iter().any(|p| p.name == *name) {
                return Err(SystemError::InvalidSignExpression(format!(
                    "argument {name:?} is unknown or already bound"
                )));
            }
        }
        let (source, mut rebound, mapping, context, own_names) = match value {
            SignValue::Stored(evaluation) => (
                &evaluation.source_sign,
                Vec::new(),
                SlotMap::identity(),
                evaluation.context.clone(),
                parameters
                    .iter()
                    .map(|p| p.name.clone())
                    .collect::<BTreeSet<_>>(),
            ),
            SignValue::Applied(token) => {
                let mut context = DerivationContext::new();
                for ((dim, name), value) in token.context_features() {
                    context = context.feature(*dim, name.clone(), value.clone());
                }
                (
                    token.source_sign(),
                    token.bound_fillers().to_vec(),
                    token.invocation_mapping().clone(),
                    context,
                    token
                        .own_residual_slots()
                        .iter()
                        .map(|p| p.name.clone())
                        .collect(),
                )
            }
        };
        if additional.is_empty() && stack.iter().any(|name| name == &source.name) {
            let mut cycle = stack.to_vec();
            cycle.push(source.name.clone());
            return Err(SystemError::SignApplicationCycle(cycle));
        }
        let mut next_stack = stack.to_vec();
        next_stack.push(source.name.clone());

        for (_, filler) in &mut rebound {
            let BoundFiller::Derived(nested) = filler else {
                continue;
            };
            let accepts = |name: &str| nested.residual_slots().iter().any(|p| p.name == name);
            let arguments = additional
                .iter()
                .filter(|(name, _)| accepts(name))
                .cloned()
                .collect::<Vec<_>>();
            let aliases = aliases
                .iter()
                .filter(|(name, _)| accepts(name))
                .cloned()
                .collect::<Vec<_>>();
            if arguments.is_empty() && aliases.is_empty() {
                continue;
            }
            // A nested argument is evaluated before the containing constructor.
            let result = self.apply_bound_arguments(
                &SignValue::Applied((**nested).clone()),
                &arguments,
                &aliases,
                stack,
                rules,
                cases,
            )?;
            *filler = self.bound_filler_from_value(&result)?;
        }
        let mut runtime = self.effective_language.clone();
        if let Some(existing) = runtime
            .signs
            .iter_mut()
            .find(|candidate| candidate.name == source.name)
        {
            *existing = source.clone();
        } else {
            runtime.signs.push(source.clone());
        }
        // A selected lexical Sign is callable too, with no parameters.
        if construction::parameters_of(&self.ontology.effective_sign(source)).is_empty() {
            let (evaluation, local_cases) =
                self.evaluate_source_sign_with_context(source, &context)?;
            cases.extend(local_cases);
            let expressions = evaluation
                .sign
                .items
                .iter()
                .filter_map(|item| match item {
                    SignItem::SignExpression(expression) => Some(expression.expression.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let mut result = SignValue::Stored(evaluation);
            for expression in expressions {
                let Expression::Case(case) = expression else {
                    return Err(SystemError::InvalidSignExpression(
                        "Sign body expression must return Sign".to_owned(),
                    ));
                };
                result = self.evaluate_sign_case(result, &case, cases, &next_stack, rules)?;
            }
            return Ok(result);
        }
        let own_arguments = additional
            .iter()
            .filter(|(name, _)| own_names.contains(name))
            .cloned()
            .collect::<Vec<_>>();
        let own_aliases = aliases
            .iter()
            .filter(|(name, _)| own_names.contains(name))
            .cloned()
            .collect::<Vec<_>>();
        let token = construction::resume_bound(
            &runtime,
            &self.ontology,
            &source.name,
            &rebound,
            &own_arguments,
            &own_aliases,
            &mapping,
        )?;
        let token = self.apply_context(token, &context)?;
        let result = self.evaluate_applied_sign(token, &next_stack, rules, cases)?;
        if let SignValue::Applied(token) = &result {
            Self::check_context(token, &context)?;
        }
        Ok(result)
    }
}
