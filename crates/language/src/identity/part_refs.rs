//! Part references bind to source nodes, including inherited interfaces.
use super::*;
use crate::phon_parts::PhonPartRef;
use crate::reference::{self, Subject};
use crate::{Expression, SignDef};
use std::collections::BTreeSet;

fn owner(language: &Language, entry: &NodeEntryV1) -> Option<String> {
    let path = entry
        .address
        .0
        .iter()
        .take_while(|segment| {
            matches!(
                segment,
                AddressSegment::Signs(_) | AddressSegment::Traits(_)
            )
        })
        .cloned()
        .collect();
    declaration_name(language, &NodeAddress(path))
}

fn flatten(source: &Language) -> Language {
    fn walk(scope: &Language, prefix: &str, flat: &mut Language) {
        for definition in &scope.traits {
            let mut definition = definition.clone();
            definition.name = format!("{prefix}{}", definition.name);
            walk(&definition.members, &format!("{}.", definition.name), flat);
            flat.traits.push(definition);
        }
        for sign in &scope.signs {
            let mut sign = sign.clone();
            sign.name = format!("{prefix}{}", sign.name);
            walk(&sign.members, &format!("{}.", sign.name), flat);
            flat.signs.push(sign);
        }
    }
    let bound = crate::specialization::qualify_members(source).unwrap_or_else(|_| source.clone());
    let mut flat = Language::new();
    walk(&bound, "", &mut flat);
    flat
}

fn view(language: &Language, registry: &crate::ontology::OntologyRegistry, name: &str) -> SignDef {
    if let Some(sign) = language.sign_named(name) {
        return registry.effective_sign(sign);
    }
    let items = crate::compile::trait_view(language, &[], name).unwrap_or_default();
    SignDef {
        exported: false,
        id: SignId::synthetic(),
        name: name.into(),
        body: items.into(),
    }
}

// Expression fragments have independently addressable children. Visit only
// inline phon leaves here so every reference has exactly one source owner.
fn visit_texts(item: &mut SignItem, action: &mut impl FnMut(&mut String)) {
    fn expression(value: &mut Expression, action: &mut impl FnMut(&mut String)) {
        match value {
            Expression::Case(case) => {
                for branch in &mut case.branches {
                    expression(&mut branch.result, action);
                }
            }
            Expression::PhonTemplate(template) => action(template),
            _ => {}
        }
    }
    match item {
        SignItem::PhonPart(part) => {
            if let Some(template) = &mut part.template {
                action(template);
            }
        }
        SignItem::Def(def) if def.path == "phon" => action(&mut def.value),
        SignItem::Constraint(value) => {
            action(&mut value.left);
            action(&mut value.right);
        }
        SignItem::SignExpression(value) => expression(&mut value.expression, action),
        SignItem::Realization(value) => {
            for branch in &mut value.expression.branches {
                expression(&mut branch.result, action);
            }
        }
        _ => {}
    }
}

fn references(text: &str) -> Vec<(usize, usize, bool, PhonPartRef)> {
    if let Ok(part) = PhonPartRef::parse(text) {
        return vec![(0, text.len(), false, part)];
    }
    reference::scan_phon_interpolations(text)
        .into_iter()
        .filter_map(|found| {
            PhonPartRef::parse(&found.inner)
                .ok()
                .map(|part| (found.start, found.end, true, part))
        })
        .collect()
}

pub(super) fn collect(language: &Language, entries: &[NodeEntryV1]) -> Vec<RefBindingV1> {
    if !entries.iter().any(|entry| entry.kind == NodeKind::PhonPart) {
        return vec![];
    }
    let flat = flatten(language);
    let (registry, _) = crate::ontology::OntologyRegistry::build(&[&flat]);
    let declarations: BTreeMap<_, _> = entries
        .iter()
        .filter(|entry| matches!(entry.kind, NodeKind::Sign | NodeKind::Trait))
        .filter_map(|entry| {
            declaration_name(language, &entry.address).map(|name| (entry.id.clone(), name))
        })
        .collect();
    let (traits, signs, _) = node_ids_by_name(language, entries, true);
    let sources: BTreeMap<_, _> = traits
        .into_iter()
        .chain(signs)
        .filter_map(|(alias, id)| declarations.get(&id).map(|name| (alias, name.clone())))
        .collect();
    let mut refs = Vec::new();
    for entry in entries {
        let Some(item) = item_at(language, &entry.address) else {
            continue;
        };
        let Some(name) = owner(language, entry) else {
            continue;
        };
        let local = view(&flat, &registry, &name);
        let target = |category: &str, part: &str| {
            let mut lexical = Some(name.as_str());
            let mut category = category;
            while let Some(scope) = lexical {
                if let Some(bound) = flat
                    .traits
                    .iter()
                    .find(|definition| definition.name == scope)
                    .and_then(|definition| {
                        definition
                            .type_params
                            .iter()
                            .find(|param| param.name == category)
                    })
                    .and_then(|param| param.bound.as_deref())
                {
                    category = bound;
                    break;
                }
                lexical = scope.rsplit_once('.').map(|(parent, _)| parent);
            }
            // Instance/member aliases point back to the source declaration;
            // type arguments do not create a new source part identity.
            let path = crate::type_ref::TypeRef::parse(category)
                .map(|value| value.path())
                .unwrap_or_else(|_| category.into());
            let source = sources.get(&path).map(String::as_str).unwrap_or(&path);
            let selected = view(&flat, &registry, source);
            let id = selected.items.iter().find_map(|item| match item {
                SignItem::PhonPart(value) if value.name == part => value.id.clone(),
                _ => None,
            });
            match id.filter(|id| entries.iter().any(|entry| entry.id == *id)) {
                Some(id) => RefTargetV1::Local {
                    target: NodeRef::new(id, NodeKind::PhonPart),
                },
                None => RefTargetV1::External {
                    expected: NodeKind::PhonPart,
                    spelling: format!("{category}[{part}]"),
                },
            }
        };
        // Definitions and selected fragments implement the unconditional
        // interface. Follow these edges when renaming a public part.
        if let SignItem::PhonPart(part) = item {
            // Inspect direct mounts from the source, before effective merging.
            let source_items = flat
                .sign_named(&name)
                .map(|sign| sign.items.to_vec())
                .or_else(|| {
                    flat.traits
                        .iter()
                        .find(|definition| definition.name == name)
                        .map(|definition| {
                            definition
                                .blocks
                                .iter()
                                .flat_map(|block| block.items.clone())
                                .collect()
                        })
                })
                .unwrap_or_default();
            let mut interface = None;
            for mount in source_items {
                if let SignItem::TraitMount { name, args, .. } = mount {
                    let category = crate::type_ref::TypeRef::mount(&name, &args)
                        .map(|value| value.to_string())
                        .unwrap_or(name);
                    let candidate = target(&category, &part.name);
                    if matches!(&candidate, RefTargetV1::Local { target } if target.id != entry.id)
                    {
                        interface = Some(candidate);
                    }
                }
            }
            let selected = target(&name, &part.name);
            if interface.is_none()
                && matches!(&selected, RefTargetV1::Local { target } if target.id != entry.id)
            {
                interface = Some(selected);
            }
            if let Some(target) = interface {
                refs.push(RefBindingV1 {
                    owner: entry.id.clone(),
                    field: "phon_part.interface".into(),
                    target,
                });
            }
        }
        let mut index = 0;
        visit_texts(&mut item.clone(), &mut |text| {
            for (_, _, _, reference) in references(text) {
                let category = match &reference.subject {
                    Subject::SelfSign => Some(name.as_str()),
                    Subject::Slot(slot) => local.items.iter().find_map(|item| match item {
                        SignItem::Slot(value) if value.name == *slot => value.constraint.category(),
                        _ => None,
                    }),
                    Subject::Binding(_) => None,
                };
                if let Some(category) = category {
                    refs.push(RefBindingV1 {
                        owner: entry.id.clone(),
                        field: format!("phon_part.ref.{index}"),
                        target: target(category, &reference.part),
                    });
                }
                index += 1;
            }
        });
    }
    refs
}

/// Rename a source part and its bound interface family, leaving unrelated
/// same-spelled parts and literal text alone. Used by identity-preserving edits.
pub fn rename_phon_part(
    language: &mut Language,
    entries: &[NodeEntryV1],
    id: &NodeId,
    name: &str,
) -> Result<(), String> {
    if !crate::phon_parts::part_name_valid(name) {
        return Err("invalid phon part name".into());
    }
    let refs = collect(language, entries);
    let mut family = BTreeSet::from([id.clone()]);
    loop {
        let before = family.len();
        for binding in &refs {
            if binding.field != "phon_part.interface" {
                continue;
            }
            if let RefTargetV1::Local { target } = &binding.target {
                if family.contains(&binding.owner) || family.contains(&target.id) {
                    family.insert(binding.owner.clone());
                    family.insert(target.id.clone());
                }
            }
        }
        if family.len() == before {
            break;
        }
    }
    let owners: BTreeSet<_> = entries
        .iter()
        .filter(|entry| family.contains(&entry.id))
        .filter_map(|entry| owner(language, entry))
        .collect();
    for entry in entries {
        if family.contains(&entry.id) {
            continue;
        }
        if let Some(SignItem::PhonPart(part)) = item_at(language, &entry.address) {
            if part.name == name
                && owner(language, entry).is_some_and(|owner| owners.contains(&owner))
            {
                return Err(format!("phon part {name:?} already exists"));
            }
        }
    }
    for entry in entries {
        let Some(item) = item_at_mut(language, &entry.address) else {
            continue;
        };
        if family.contains(&entry.id) {
            if let SignItem::PhonPart(part) = item {
                part.name = name.into();
            }
        }
        let mut index = 0;
        visit_texts(item, &mut |text| {
            let changes = references(text).into_iter().filter_map(|(start, end, braces, mut part)| {
                let field = format!("phon_part.ref.{index}"); index += 1;
                let bound = refs.iter().any(|binding| binding.owner == entry.id && binding.field == field
                    && matches!(&binding.target, RefTargetV1::Local { target } if family.contains(&target.id)));
                if !bound { return None; }
                part.part = name.into();
                Some((start, end, if braces { format!("{{{}}}", part.render()) } else { part.render() }))
            }).collect::<Vec<_>>();
            for (start, end, replacement) in changes.into_iter().rev() {
                text.replace_range(start..end, &replacement);
            }
        });
    }
    Ok(())
}
