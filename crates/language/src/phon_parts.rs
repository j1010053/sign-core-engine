//! Named, immutable phonological material projections.
//! Selectors address an occurrence's published interface, never scalar paths.

use crate::construction::{BoundFiller, DerivedToken};
use crate::reference::{self, Subject};
use crate::{SignDef, SignId, SignItem, SourceLocation};
use std::collections::BTreeMap;
pub(crate) mod schedule;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{code}: {message}")]
pub struct PhonPartError {
    pub code: &'static str,
    pub message: String,
}

impl PhonPartError {
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// A statically bound name, not a numeric or computed index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhonPartRef {
    pub subject: Subject,
    pub part: String,
}

pub(crate) fn part_name_valid(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|ch| ch.is_alphabetic() || ch == '_')
        && name
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '-')
}

impl PhonPartRef {
    pub fn parse(source: &str) -> Result<Self, PhonPartError> {
        let invalid = || PhonPartError::new("PHON_PART_INVALID_SELECTOR", source);
        let (subject, suffix) = source.trim().split_once('[').ok_or_else(invalid)?;
        let part = suffix.strip_suffix(']').ok_or_else(invalid)?;
        if !part_name_valid(part) {
            return Err(invalid());
        }
        let subject = reference::parse(&reference::SUBJECT_ONLY, subject)
            .map_err(|_| invalid())?
            .subject;
        Ok(Self {
            subject,
            part: part.to_owned(),
        })
    }

    pub fn render(&self) -> String {
        let subject = match &self.subject {
            Subject::SelfSign => "$self".to_owned(),
            Subject::Slot(name) => format!("$slot.{name}"),
            Subject::Binding(name) => format!("${name}"),
        };
        format!("{subject}[{}]", self.part)
    }
}

pub(crate) fn has_parts(sign: &crate::SignDef) -> bool {
    sign.items
        .iter()
        .any(|item| matches!(item, crate::SignItem::PhonPart(_)))
}

/// One material reference at its actual pre-phonology position (UTF-8 bytes).
/// Nested origins retain their owner path when a part is re-exported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartEmission {
    pub reference: String,
    pub owner_path: Vec<String>,
    /// Path to the producer occurrence (the reference owner plus its slot).
    pub occurrence_path: Vec<String>,
    pub source_sign: SignId,
    pub definition_id: Option<crate::NodeId>,
    pub part: Option<String>,
    pub definition: SourceLocation,
    pub shadowed_definitions: Vec<crate::PhonPartDefinition>,
    pub start: usize,
    pub end: usize,
    pub template_start: usize,
    pub template_end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PhonMaterial {
    pub text: String,
    pub emissions: Vec<PartEmission>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResolvedForm {
    pub parts: BTreeMap<String, PhonMaterial>,
    pub whole: Option<PhonMaterial>,
}

pub(crate) fn needs_material(sign: &SignDef) -> bool {
    has_parts(sign)
        || sign.items.iter().any(|item| match item {
            SignItem::Def(def) if def.path == "phon" => {
                reference::scan_phon_interpolations(&def.value)
                    .iter()
                    .any(|r| r.part.is_some())
            }
            _ => false,
        })
}

pub(crate) fn conditional_slot_targets(sign: &SignDef) -> std::collections::BTreeSet<String> {
    conditional_expression_targets(sign.items.iter().filter_map(|item| match item {
        SignItem::SignExpression(value) => Some(&value.expression),
        _ => None,
    }))
}

pub(crate) fn conditional_expression_targets<'a>(
    expressions: impl Iterator<Item = &'a crate::Expression>,
) -> std::collections::BTreeSet<String> {
    fn expression(value: &crate::Expression, targets: &mut std::collections::BTreeSet<String>) {
        match value {
            crate::Expression::Case(case) => {
                for branch in &case.branches {
                    expression(&branch.result, targets);
                }
            }
            crate::Expression::SignFragment(items)
            | crate::Expression::DimFragment { items, .. } => {
                for item in items {
                    match item {
                        SignItem::SlotFeatureBinding(binding) => {
                            targets.insert(binding.slot.clone());
                        }
                        SignItem::SignExpression(value) => expression(&value.expression, targets),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    let mut targets = std::collections::BTreeSet::new();
    for value in expressions {
        expression(value, &mut targets);
    }
    targets
}

pub(crate) fn resolve(token: &DerivedToken) -> Result<ResolvedForm, PhonPartError> {
    let mut resolver = Resolver {
        token,
        active: Vec::new(),
        parts: BTreeMap::new(),
    };
    for item in &token.rule_sign.items {
        if let SignItem::PhonPart(part) = item {
            resolver.part(&part.name)?;
        }
    }
    let whole = token
        .rule_sign
        .items
        .iter()
        .rev()
        .find_map(|item| match item {
            SignItem::Def(def) if def.path == "phon" => Some(def.value.as_str()),
            _ => None,
        });
    let whole = match whole {
        Some(template) => Some(resolver.expand(template)?),
        None if has_parts(&token.rule_sign) => None,
        None => Some(PhonMaterial::default()),
    };
    Ok(ResolvedForm {
        parts: resolver.parts,
        whole,
    })
}

pub(crate) fn expand(token: &DerivedToken, template: &str) -> Result<PhonMaterial, PhonPartError> {
    Resolver {
        token,
        active: Vec::new(),
        parts: token
            .resolved_form
            .as_ref()
            .map(|form| form.parts.clone())
            .unwrap_or_default(),
    }
    .expand(template)
}

pub(crate) fn validate_positions(
    token: &DerivedToken,
    material: &PhonMaterial,
) -> Result<(), PhonPartError> {
    use crate::ConstraintPredicate;
    for constraint in token.rule_sign.items.iter().filter_map(|item| match item {
        SignItem::Constraint(value) => Some(value),
        _ => None,
    }) {
        if constraint.predicate == ConstraintPredicate::Equal {
            continue;
        }
        let interval = |operand: &str| -> Result<(usize, usize), PhonPartError> {
            let spans: Vec<_> = material
                .emissions
                .iter()
                .filter(|emission| emission.owner_path.is_empty() && emission.reference == operand)
                .collect();
            if spans.len() > 1 {
                return Err(PhonPartError::new("PHON_FORM_POSITION_AMBIGUOUS", operand));
            }
            let span = spans
                .first()
                .filter(|span| {
                    material.text[span.start..span.end]
                        .chars()
                        .any(|ch| !ch.is_whitespace() && ch != '+')
                })
                .ok_or_else(|| PhonPartError::new("PHON_FORM_POSITION_MISSING", operand))?;
            Ok((span.start, span.end))
        };
        let left = interval(&constraint.left)?;
        let right = interval(&constraint.right)?;
        let satisfied = match constraint.predicate {
            ConstraintPredicate::Before => left.1 <= right.0,
            ConstraintPredicate::Adjacent => {
                let gap = if left.1 <= right.0 {
                    Some(&material.text[left.1..right.0])
                } else if right.1 <= left.0 {
                    Some(&material.text[right.1..left.0])
                } else {
                    None
                };
                gap.is_some_and(|text| text.chars().all(|ch| ch.is_whitespace() || ch == '+'))
            }
            ConstraintPredicate::Equal => true,
        };
        if !satisfied {
            return Err(PhonPartError::new(
                "PHON_FORM_POSITION_CONFLICT",
                format!(
                    "{}({}, {})",
                    constraint.predicate.keyword(),
                    constraint.left,
                    constraint.right
                ),
            ));
        }
    }
    Ok(())
}

struct Resolver<'a> {
    token: &'a DerivedToken,
    active: Vec<String>,
    parts: BTreeMap<String, PhonMaterial>,
}

impl Resolver<'_> {
    fn part(&mut self, name: &str) -> Result<PhonMaterial, PhonPartError> {
        if let Some(value) = self.parts.get(name) {
            return Ok(value.clone());
        }
        if self.active.iter().any(|part| part == name) {
            let mut cycle = self.active.clone();
            cycle.push(name.to_owned());
            return Err(PhonPartError::new("PHON_PART_CYCLE", cycle.join(" -> ")));
        }
        let part = self
            .token
            .rule_sign
            .items
            .iter()
            .rev()
            .find_map(|item| match item {
                SignItem::PhonPart(part) if part.name == name => Some(part),
                _ => None,
            })
            .ok_or_else(|| PhonPartError::new("PHON_PART_INTERFACE_MISMATCH", name))?;
        let template = part
            .template
            .as_deref()
            .ok_or_else(|| PhonPartError::new("PHON_PART_UNBOUND", name))?;
        self.active.push(name.to_owned());
        let value = self.expand(template)?;
        self.active.pop();
        self.parts.insert(name.to_owned(), value.clone());
        Ok(value)
    }

    fn expand(&mut self, template: &str) -> Result<PhonMaterial, PhonPartError> {
        let template = template
            .strip_prefix('/')
            .and_then(|v| v.strip_suffix('/'))
            .unwrap_or(template);
        let mut result = PhonMaterial::default();
        let mut cursor = 0;
        for found in reference::scan_phon_interpolations(template) {
            result.text.push_str(&template[cursor..found.start]);
            let subject = found.subject.as_ref().map_err(|error| {
                PhonPartError::new("PHON_PART_INVALID_SELECTOR", error.to_string())
            })?;
            let (
                material,
                source_sign,
                definition,
                definition_id,
                shadowed_definitions,
                nested_owner,
            ) = match subject {
                Subject::SelfSign => {
                    let name = found.part.as_deref().ok_or_else(|| {
                        PhonPartError::new("PHON_PART_CYCLE", "whole self interpolation")
                    })?;
                    let material = self.part(name)?;
                    let location = self
                        .token
                        .rule_sign
                        .items
                        .iter()
                        .rev()
                        .find_map(|item| match item {
                            SignItem::PhonPart(part) if part.name == name => Some(part.source),
                            _ => None,
                        })
                        .unwrap_or_default();
                    let id = self
                        .token
                        .rule_sign
                        .items
                        .iter()
                        .rev()
                        .find_map(|item| match item {
                            SignItem::PhonPart(part) if part.name == name => part.id.clone(),
                            _ => None,
                        });
                    let shadowed = self
                        .token
                        .rule_sign
                        .items
                        .iter()
                        .rev()
                        .find_map(|item| match item {
                            SignItem::PhonPart(part) if part.name == name => {
                                Some(part.shadowed.clone())
                            }
                            _ => None,
                        })
                        .unwrap_or_default();
                    (
                        material,
                        self.token.construction_id.clone(),
                        location,
                        id,
                        shadowed,
                        None,
                    )
                }
                Subject::Slot(slot) => {
                    let Some((_, filler)) = self
                        .token
                        .bound_fillers()
                        .iter()
                        .find(|(name, _)| name == slot)
                    else {
                        // Required omissions are rejected by the saturation boundary.
                        cursor = found.end;
                        continue;
                    };
                    match filler {
                        BoundFiller::Derived(child) => {
                            if !child.is_saturated() {
                                return Err(PhonPartError::new(
                                    "PHON_PART_UNSATURATED",
                                    child.missing_required().join(", "),
                                ));
                            }
                            let material = if let Some(part) = &found.part {
                                child.phon_part(part)?.clone()
                            } else if let Some(material) = &child.realized_material {
                                if child
                                    .realized_phon_input()
                                    .is_some_and(|input| input != material.text)
                                {
                                    // A whole-child phon rewrite can change length. Its
                                    // internal pre-rule offsets are not parent offsets.
                                    PhonMaterial {
                                        text: child.realized_phon_input().unwrap().into(),
                                        emissions: Vec::new(),
                                    }
                                } else {
                                    material.clone()
                                }
                            } else if let Some(input) = child.realized_phon_input() {
                                PhonMaterial {
                                    text: input.into(),
                                    emissions: Vec::new(),
                                }
                            } else if let Some(form) = &child.resolved_form {
                                form.whole.clone().ok_or_else(|| {
                                    PhonPartError::new("PHON_WHOLE_UNDEFINED", &child.construction)
                                })?
                            } else {
                                PhonMaterial {
                                    text: child
                                        .realized_phon_input()
                                        .map(str::to_owned)
                                        .unwrap_or_else(|| child.symbolic_phon_form()),
                                    emissions: Vec::new(),
                                }
                            };
                            let location = child
                                .rule_sign
                                .items
                                .iter()
                                .rev()
                                .find_map(|item| match item {
                                    SignItem::PhonPart(part)
                                        if Some(&part.name) == found.part.as_ref() =>
                                    {
                                        Some(part.source)
                                    }
                                    _ => None,
                                })
                                .unwrap_or_default();
                            let id =
                                child
                                    .rule_sign
                                    .items
                                    .iter()
                                    .rev()
                                    .find_map(|item| match item {
                                        SignItem::PhonPart(part)
                                            if Some(&part.name) == found.part.as_ref() =>
                                        {
                                            part.id.clone()
                                        }
                                        _ => None,
                                    });
                            let shadowed = child
                                .rule_sign
                                .items
                                .iter()
                                .rev()
                                .find_map(|item| match item {
                                    SignItem::PhonPart(part)
                                        if Some(&part.name) == found.part.as_ref() =>
                                    {
                                        Some(part.shadowed.clone())
                                    }
                                    _ => None,
                                })
                                .unwrap_or_default();
                            (
                                material,
                                child.construction_id.clone(),
                                location,
                                id,
                                shadowed,
                                Some(slot.clone()),
                            )
                        }
                        BoundFiller::Owned { committed, .. } => {
                            if found.part.is_some() {
                                return Err(PhonPartError::new(
                                    "PHON_PART_CONTEXT_CYCLE",
                                    format!("unresolved occurrence {slot}"),
                                ));
                            }
                            let text = self
                                .token
                                .fillers
                                .iter()
                                .find(|snapshot| snapshot.slot == *slot)
                                .and_then(|snapshot| {
                                    snapshot.phon.iter().find(|(name, _)| name == "phon")
                                })
                                .map(|(_, value)| {
                                    value
                                        .strip_prefix('/')
                                        .and_then(|v| v.strip_suffix('/'))
                                        .unwrap_or(value)
                                        .to_owned()
                                })
                                .unwrap_or_default();
                            (
                                PhonMaterial {
                                    text,
                                    emissions: Vec::new(),
                                },
                                committed.id.clone(),
                                SourceLocation::unknown(),
                                None,
                                Vec::new(),
                                Some(slot.clone()),
                            )
                        }
                    }
                }
                Subject::Binding(_) => {
                    return Err(PhonPartError::new("PHON_PART_WRONG_CONTEXT", &found.inner))
                }
            };
            let start = result.text.len();
            result.text.push_str(&material.text);
            for mut emission in material.emissions {
                emission.start += start;
                emission.end += start;
                if let Some(slot) = &nested_owner {
                    emission.owner_path.insert(0, slot.clone());
                    emission.occurrence_path.insert(0, slot.clone());
                }
                result.emissions.push(emission);
            }
            result.emissions.push(PartEmission {
                reference: found.inner,
                owner_path: Vec::new(),
                source_sign,
                definition_id,
                part: found.part,
                occurrence_path: nested_owner.into_iter().collect(),
                definition,
                shadowed_definitions,
                start,
                end: result.text.len(),
                template_start: found.start,
                template_end: found.end,
            });
            cursor = found.end;
        }
        result.text.push_str(&template[cursor..]);
        Ok(result)
    }
}
