//! Debug this module with `CONLANG_LOG=language::system::validation::schemas=debug`; logs go to the host subscriber.
//! Effective feature, role, slot and realization schema contracts.

use super::{fused_reference_pair, scrutinee_slot, template_references, trait_validation_view};
use crate::diagnostic::{Diagnostic, DiagnosticSource, Severity, SourceLocation, ValidationReport};
use crate::ontology::OntologyRegistry;
use crate::{construction, reference, Dim, Expression, Language, SignDef, SignItem};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::system) fn validate_typed_schemas(
    language: &Language,
    externals: &[&Language],
    registry: &OntologyRegistry,
    report: &mut ValidationReport,
) {
    conlang_observability::trace_entry!(
        "language::system::validation::schemas",
        "validate_typed_schemas"
    );
    let mut scope_languages = externals.to_vec();
    scope_languages.push(language);
    let type_param_scopes = crate::ontology::trait_type_param_scopes(&scope_languages);
    super::parts::validate(language, externals, registry, report);

    fn expression_leaves<'a>(expression: &'a Expression, output: &mut Vec<&'a Expression>) {
        match expression {
            Expression::Case(case) => {
                for branch in &case.branches {
                    expression_leaves(&branch.result, output);
                }
            }
            expression => output.push(expression),
        }
    }

    fn collect_sign_fragments(
        expression: &Expression,
        inherited: &[SignItem],
        output: &mut Vec<Vec<SignItem>>,
    ) {
        match expression {
            Expression::SignFragment(items) | Expression::DimFragment { items, .. } => {
                let mut context = inherited.to_vec();
                context.extend(items.iter().cloned());
                output.push(context.clone());
                for item in items {
                    collect_item_fragments(item, &context, output);
                }
            }
            Expression::Case(case) => {
                for branch in &case.branches {
                    collect_sign_fragments(&branch.result, inherited, output);
                }
            }
            Expression::Projection { value, .. } => {
                collect_sign_fragments(value, inherited, output)
            }
            _ => {}
        }
    }

    fn collect_item_fragments(
        item: &SignItem,
        inherited: &[SignItem],
        output: &mut Vec<Vec<SignItem>>,
    ) {
        match item {
            SignItem::SignExpression(expression) => {
                collect_sign_fragments(&expression.expression, inherited, output)
            }
            SignItem::FeatureExpression(expression) => {
                collect_sign_fragments(&expression.expression, inherited, output)
            }
            SignItem::RoleExpression(expression) => {
                collect_sign_fragments(&expression.expression, inherited, output)
            }
            SignItem::Realization(realization) => {
                for branch in &realization.expression.branches {
                    collect_sign_fragments(&branch.result, inherited, output);
                }
            }
            _ => {}
        }
    }

    fn slot_feature_read(value: &str) -> Option<(String, String)> {
        let reference = reference::parse(&reference::SLOT_SYN_FEATURE, value).ok()?;
        Some((reference.slot()?.to_owned(), reference.path.clone()?))
    }

    fn category_feature_domain(
        language: &Language,
        externals: &[&Language],
        registry: &OntologyRegistry,
        category: &str,
        feature: &str,
    ) -> Option<Vec<String>> {
        if !registry.has_type(category) {
            return None;
        }
        let view = std::iter::once(language)
            .chain(externals.iter().copied())
            .find_map(|language| language.sign_named(category))
            .map(|sign| registry.effective_sign(sign))
            .unwrap_or_else(|| trait_validation_view(language, externals, registry, category));
        view.body
            .content
            .items
            .into_iter()
            .rev()
            .find_map(|item| match item {
                SignItem::FeatureDecl(declaration)
                    if declaration.dim == Dim::Syn && declaration.name == feature =>
                {
                    Some(declaration.values)
                }
                _ => None,
            })
    }

    fn inherited_items(
        source: &SignDef,
        registry: &OntologyRegistry,
        type_param_scopes: &crate::ontology::TraitTypeParamScopes,
    ) -> Vec<SignItem> {
        let mut items = Vec::new();
        for provenance in registry.inheritance_order(source) {
            // 泛型 trait 的內容必須經帶實參的 mount 展開；ontology projection
            // 沒有實參環境，只能拿到 `[T]` 之類的抽象原稿。若再和 expanded
            // source 合併，就會把同一個 role 看成 `[T]` 與 `[Concrete]` 兩份
            // 不相容契約。非泛型 trait 仍保留 legacy projection。
            if type_param_scopes
                .get(&provenance.trait_name)
                .is_some_and(|params| !params.is_empty())
            {
                continue;
            }
            if let Some(node) = registry.node(&provenance.trait_name) {
                items.extend(node.items.iter().cloned());
            }
        }
        items.extend(source.items.iter().cloned());
        items
    }
    fn validate_inherited_contracts(
        owner: &str,
        source: &SignDef,
        registry: &OntologyRegistry,
        type_param_scopes: &crate::ontology::TraitTypeParamScopes,
        report: &mut ValidationReport,
    ) {
        let mut features = BTreeMap::<(Dim, String), crate::FeatureDecl>::new();
        let mut roles = BTreeMap::<String, crate::RoleDecl>::new();
        for item in inherited_items(source, registry, type_param_scopes) {
            match item {
                SignItem::FeatureDecl(feature) => {
                    let key = (feature.dim, feature.name.clone());
                    if let Some(shadowed) = features.insert(key.clone(), feature.clone()) {
                        // Q1:**型別宣告一次,不得改變**(與 ROLE_SCHEMA_CONFLICT /
                        // SLOT_CONFLICT 同級)。feature 的值域是「這個語言的範式
                        // 長什麼樣」,是語言層級的事實,一處說了算。
                        //
                        // 收窄不會因此失去出口——「這個類只有單數」寫**賦值**
                        // (`number = singular`)即可,而賦值層還能表達未定案,
                        // 表達力比重宣告值域更強。
                        //
                        // 先前是 Warning + 訊息說「resolves A over B」,也就是承認
                        // 會靜默挑一個。而挑法無法從語法讀出意圖:`enum(sg)` 可能
                        // 是收窄(單數專用類),`enum(sg,dual,pl)` 可能是擴充(有
                        // 雙數的語言),交集與聯集各會做錯一整類案例。
                        if shadowed.values != feature.values {
                            report.push(
                                Diagnostic::new(
                                    Severity::Error,
                                    "FEATURE_DECLARATION_SHADOWED",
                                    format!(
                                        "{owner:?} re-declares {}.{} as enum({}) over enum({}); \
                                         a feature domain is declared once — to narrow it for a \
                                         subclass, assign a value instead",
                                        key.0.keyword(),
                                        key.1,
                                        feature.values.join(", "),
                                        shadowed.values.join(", ")
                                    ),
                                )
                                .with_sources(vec![
                                    DiagnosticSource {
                                        owner: owner.to_owned(),
                                        path: Some(format!("{}.{}", key.0.keyword(), key.1)),
                                        location: feature.source,
                                    },
                                    DiagnosticSource {
                                        owner: owner.to_owned(),
                                        path: Some(format!("{}.{}", key.0.keyword(), key.1)),
                                        location: shadowed.source,
                                    },
                                ]),
                            );
                        }
                    }
                }
                SignItem::RoleDecl(role) => {
                    if let Some(previous) = roles.insert(role.name.clone(), role.clone()) {
                        if previous.constraint != role.constraint
                            || previous.optional != role.optional
                        {
                            report.push(
                                Diagnostic::new(
                                    Severity::Error,
                                    "ROLE_SCHEMA_CONFLICT",
                                    format!(
                                        "{owner:?} gives role {:?} incompatible contracts [{}]{} and [{}]{}",
                                        role.name,
                                        previous.constraint.display_name(),
                                        if previous.optional { "?" } else { "" },
                                        role.constraint.display_name(),
                                        if role.optional { "?" } else { "" },
                                    ),
                                )
                                .with_sources(vec![
                                    DiagnosticSource {
                                        owner: owner.to_owned(),
                                        path: Some(format!("sem.roles.{}", role.name)),
                                        location: previous.source,
                                    },
                                    DiagnosticSource {
                                        owner: owner.to_owned(),
                                        path: Some(format!("sem.roles.{}", role.name)),
                                        location: role.source,
                                    },
                                ]),
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    }

    for sign in &language.signs {
        validate_inherited_contracts(&sign.name, sign, registry, &type_param_scopes, report);
    }
    for trait_def in &language.traits {
        let source = SignDef {
            exported: false,
            id: crate::SignId::synthetic(),
            name: trait_def.name.clone(),
            body: (crate::compile::trait_view(language, externals, &trait_def.name)
                .unwrap_or_default())
            .into(),
        };
        validate_inherited_contracts(
            &trait_def.name,
            &source,
            registry,
            &type_param_scopes,
            report,
        );
    }

    let mut candidates = language
        .signs
        .iter()
        .map(|sign| (sign.name.clone(), registry.effective_sign(sign)))
        .collect::<Vec<_>>();
    candidates.extend(language.traits.iter().map(|trait_def| {
        (
            trait_def.name.clone(),
            trait_validation_view(language, externals, registry, &trait_def.name),
        )
    }));
    let roots = candidates.clone();
    for (owner, effective) in roots {
        let mut fragments = Vec::new();
        for item in &effective.items {
            collect_item_fragments(item, &[], &mut fragments);
        }
        for (index, fragment) in fragments.into_iter().enumerate() {
            // Before the compile expansion pass a fragment may still contain
            // a trait macro.  Its complete contract is validated by the
            // ordered-language pass after the macro has been expanded.
            if fragment.iter().any(|item| {
                matches!(
                    item,
                    SignItem::TraitMount {
                        kind: crate::TraitMountKind::Whole | crate::TraitMountKind::Block(_),
                        ..
                    }
                )
            }) {
                continue;
            }
            let mut virtual_sign = effective.clone();
            virtual_sign.name = format!("{owner}#SignContext[{index}]");
            virtual_sign.items.extend(fragment);
            candidates.push((
                virtual_sign.name.clone(),
                registry.effective_sign(&virtual_sign),
            ));
        }
    }

    for (owner, effective) in candidates {
        for item in &effective.items {
            let dim = match item {
                SignItem::FeatureDecl(feature) => Some(feature.dim),
                SignItem::FeatureValue(feature) => Some(feature.dim),
                SignItem::FeatureExpression(feature) => Some(feature.dim),
                _ => None,
            };
            // P71-C:`prag` 已納入 typed feature 支援(R2 需要一個宣告值域的出口)。
            // `phon` 仍不支援:其內容是 UR/模板與 DSL 音變規則,不是 enum 值域欄位。
            if let Some(dim @ Dim::Phon) = dim {
                report.push(
                    Diagnostic::new(
                        Severity::Error,
                        "FEATURE_DIMENSION_UNSUPPORTED",
                        format!(
                            "{owner:?} declares or writes a typed feature in unsupported {} dimension",
                            dim.keyword()
                        ),
                    )
                    .with_sources(vec![DiagnosticSource {
                        owner: owner.clone(),
                        path: Some(format!("{}.feature", dim.keyword())),
                        location: SourceLocation::unknown(),
                    }]),
                );
            }
        }
        let slots = construction::slots_of(&effective);
        for slot in &slots {
            let Some(required) = slot.constraint.category() else {
                continue;
            };
            let abstract_here = type_param_scopes
                .get(&owner)
                .is_some_and(|params| params.contains_key(required));
            if registry.has_type(required) || abstract_here {
                continue;
            }
            let path = format!("slot {}", slot.name);
            let already_reported = report.diagnostics().iter().any(|diagnostic| {
                diagnostic.code == "SLOT_UNKNOWN_CATEGORY"
                    && diagnostic.sources.iter().any(|source| {
                        source.owner == owner && source.path.as_deref() == Some(path.as_str())
                    })
            });
            if !already_reported {
                report.push(
                    Diagnostic::new(
                        Severity::Error,
                        "SLOT_UNKNOWN_CATEGORY",
                        format!(
                            "slot {:?} in {owner:?} requires unknown category {:?}{}",
                            slot.name,
                            required,
                            registry.missing_name_hint(required)
                        ),
                    )
                    .with_sources(vec![DiagnosticSource {
                        owner: owner.clone(),
                        path: Some(path),
                        location: SourceLocation::unknown(),
                    }]),
                );
            }
        }
        let declarations = effective
            .items
            .iter()
            .filter_map(|item| match item {
                SignItem::FeatureDecl(feature) => {
                    Some(((feature.dim, feature.name.clone()), feature))
                }
                _ => None,
            })
            .collect::<BTreeMap<_, _>>();
        let mut slot_feature_targets = BTreeSet::new();
        for binding in effective.items.iter().filter_map(|item| match item {
            SignItem::SlotFeatureBinding(binding) => Some(binding),
            _ => None,
        }) {
            let source = vec![DiagnosticSource {
                owner: owner.clone(),
                path: Some(format!(
                    "syn.slot_features.{}.{}",
                    binding.slot, binding.feature
                )),
                location: binding.source,
            }];
            if !slot_feature_targets.insert((binding.slot.clone(), binding.feature.clone())) {
                report.push(
                    Diagnostic::new(
                        Severity::Error,
                        "SLOT_FEATURE_DUPLICATE_TARGET",
                        format!(
                            "{owner:?} assigns slot feature {}.{} more than once",
                            binding.slot, binding.feature
                        ),
                    )
                    .with_sources(source),
                );
                continue;
            }
            let Some(target_slot) = slots.iter().find(|slot| slot.name == binding.slot) else {
                report.push(
                    Diagnostic::new(
                        Severity::Error,
                        "SLOT_FEATURE_UNKNOWN_TARGET",
                        format!(
                            "{owner:?} binds feature {:?} on unknown slot {:?}",
                            binding.feature, binding.slot
                        ),
                    )
                    .with_sources(source),
                );
                continue;
            };
            let Some(target_category) = target_slot.constraint.category() else {
                report.push(
                    Diagnostic::new(
                        Severity::Error,
                        "SLOT_FEATURE_ANY_SIGN_TARGET",
                        format!(
                            "{owner:?} cannot bind feature {:?} on unconstrained [*] slot {:?}",
                            binding.feature, binding.slot
                        ),
                    )
                    .with_sources(source),
                );
                continue;
            };
            let target_domain = category_feature_domain(
                language,
                externals,
                registry,
                target_category,
                &binding.feature,
            );
            if target_domain.is_none() {
                report.push(
                    Diagnostic::new(
                        Severity::Warning,
                        "SLOT_FEATURE_TARGET_RUNTIME_TYPED",
                        format!(
                            "{owner:?} slot {:?} category [{target_category}] is broader than syn feature {:?}; each actual filler is checked at runtime",
                            binding.slot, binding.feature
                        ),
                    )
                    .with_sources(source.clone()),
                );
            }

            if let Some((source_slot_name, source_feature)) = slot_feature_read(&binding.value) {
                let Some(source_slot) = slots.iter().find(|slot| slot.name == source_slot_name)
                else {
                    report.push(
                        Diagnostic::new(
                            Severity::Error,
                            "SLOT_FEATURE_UNKNOWN_SOURCE",
                            format!(
                                "{owner:?} slot feature binding reads unknown slot {source_slot_name:?}"
                            ),
                        )
                        .with_sources(source),
                    );
                    continue;
                };
                let Some(source_category) = source_slot.constraint.category() else {
                    report.push(
                        Diagnostic::new(
                            Severity::Error,
                            "SLOT_FEATURE_ANY_SIGN_SOURCE",
                            format!(
                                "{owner:?} cannot statically read syn feature {source_feature:?} from unconstrained [*] slot {source_slot_name:?}"
                            ),
                        )
                        .with_sources(source),
                    );
                    continue;
                };
                let source_domain = category_feature_domain(
                    language,
                    externals,
                    registry,
                    source_category,
                    &source_feature,
                );
                if source_domain.is_none() {
                    report.push(
                        Diagnostic::new(
                            Severity::Warning,
                            "SLOT_FEATURE_SOURCE_RUNTIME_TYPED",
                            format!(
                                "{owner:?} source slot {source_slot_name:?} category [{source_category}] is broader than syn feature {source_feature:?}; the actual filler is checked at runtime"
                            ),
                        )
                        .with_sources(source.clone()),
                    );
                }
                if let (Some(source_domain), Some(target_domain)) =
                    (source_domain.as_ref(), target_domain.as_ref())
                {
                    let incompatible = source_domain
                        .iter()
                        .filter(|value| !target_domain.contains(value))
                        .cloned()
                        .collect::<Vec<_>>();
                    if !incompatible.is_empty() {
                        report.push(
                            Diagnostic::new(
                                Severity::Error,
                                "SLOT_FEATURE_DOMAIN_MISMATCH",
                                format!(
                                    "{owner:?} source enum({}) can produce values outside target enum({}): {}",
                                    source_domain.join(", "),
                                    target_domain.join(", "),
                                    incompatible.join(", ")
                                ),
                            )
                            .with_sources(source),
                        );
                    }
                }
            } else if binding.value.starts_with('$') {
                report.push(
                    Diagnostic::new(
                        Severity::Error,
                        "SLOT_FEATURE_INVALID_SOURCE",
                        format!(
                            "{owner:?} slot feature value must be a literal or `$slot.NAME.syn.FEATURE`"
                        ),
                    )
                    .with_sources(source),
                );
            } else if target_domain
                .as_ref()
                .is_some_and(|domain| !domain.contains(&binding.value))
            {
                let target_domain = target_domain.as_ref().expect("checked above");
                report.push(
                    Diagnostic::new(
                        Severity::Error,
                        "SLOT_FEATURE_VALUE_OUT_OF_DOMAIN",
                        format!(
                            "{owner:?} assigns {:?} outside enum({}) to slot {:?}.{}",
                            binding.value,
                            target_domain.join(", "),
                            binding.slot,
                            binding.feature
                        ),
                    )
                    .with_sources(source),
                );
            }
        }
        for value in effective.items.iter().filter_map(|item| match item {
            SignItem::FeatureValue(value) => Some(value),
            _ => None,
        }) {
            let key = (value.dim, value.name.clone());
            match declarations.get(&key) {
                None => report.push(
                    Diagnostic::new(
                        Severity::Error,
                        "FEATURE_UNDECLARED",
                        format!(
                            "{owner:?} assigns undeclared {} feature {:?}",
                            value.dim.keyword(),
                            value.name
                        ),
                    )
                    .with_sources(vec![DiagnosticSource {
                        owner: owner.clone(),
                        path: Some(format!("{}.{}", value.dim.keyword(), value.name)),
                        location: value.source,
                    }]),
                ),
                // 值域必須整個落在宣告域內:未定案(多候選)時每一個候選都要合法,
                // 否則「留給構式決議」會把一個非法值一路帶到構式層才爆。
                Some(declaration)
                    if value
                        .values
                        .iter()
                        .any(|candidate| !declaration.values.contains(candidate)) =>
                {
                    report.push(
                        Diagnostic::new(
                            Severity::Error,
                            "FEATURE_VALUE_OUT_OF_DOMAIN",
                            format!(
                                "{owner:?} assigns {:?} outside enum({}) for {}.{}",
                                value.values.join(" | "),
                                declaration.values.join(", "),
                                value.dim.keyword(),
                                value.name
                            ),
                        )
                        .with_sources(vec![DiagnosticSource {
                            owner: owner.clone(),
                            path: Some(format!("{}.{}", value.dim.keyword(), value.name)),
                            location: value.source,
                        }]),
                    )
                }
                Some(_) => {}
            }
        }
        for expression in effective.items.iter().filter_map(|item| match item {
            SignItem::FeatureExpression(expression) => Some(expression),
            _ => None,
        }) {
            let key = (expression.dim, expression.name.clone());
            let Some(declaration) = declarations.get(&key) else {
                report.push(
                    Diagnostic::new(
                        Severity::Error,
                        "FEATURE_EXPRESSION_UNDECLARED",
                        format!(
                            "{owner:?} assigns undeclared {} feature {:?} with a typed case",
                            expression.dim.keyword(),
                            expression.name
                        ),
                    )
                    .with_sources(vec![DiagnosticSource {
                        owner: owner.clone(),
                        path: Some(format!("{}.{}", expression.dim.keyword(), expression.name)),
                        location: expression.source,
                    }]),
                );
                continue;
            };
            let Expression::Case(_) = &expression.expression else {
                report.push(Diagnostic::new(
                    Severity::Error,
                    "FEATURE_EXPRESSION_NOT_CASE",
                    format!("{owner:?} feature expression must contain a typed case"),
                ));
                continue;
            };
            let mut leaves = Vec::new();
            expression_leaves(&expression.expression, &mut leaves);
            for leaf in leaves {
                if let Expression::EnumValue(value) = leaf {
                    if !declaration.values.contains(value) {
                        report.push(
                            Diagnostic::new(
                                Severity::Error,
                                "FEATURE_EXPRESSION_VALUE_OUT_OF_DOMAIN",
                                format!(
                                    "{owner:?} feature case returns {value:?} outside enum({}) for {}.{}",
                                    declaration.values.join(", "),
                                    expression.dim.keyword(),
                                    expression.name
                                ),
                            )
                            .with_sources(vec![DiagnosticSource {
                                owner: owner.clone(),
                                path: Some(format!(
                                    "{}.{}",
                                    expression.dim.keyword(),
                                    expression.name
                                )),
                                location: expression.source,
                            }]),
                        );
                    }
                }
            }
        }
        for rule in effective.items.iter().filter_map(|item| match item {
            SignItem::FeatureRule(rule) => Some(rule),
            _ => None,
        }) {
            for (index, branch) in std::iter::once(rule.body.as_str())
                .chain(rule.else_chain.iter().map(String::as_str))
                .chain(rule.then_chain.iter().map(String::as_str))
                .enumerate()
            {
                let Some((lhs, rhs)) = branch.split_once("=>") else {
                    continue;
                };
                let name = lhs.trim();
                let location = if index == 0 {
                    rule.source
                } else {
                    rule.branch_sources
                        .get(index - 1)
                        .copied()
                        .unwrap_or(rule.source)
                };
                let Some(declaration) = declarations.get(&(rule.dim, name.to_owned())) else {
                    report.push(
                        Diagnostic::new(
                            Severity::Error,
                            "FEATURE_RULE_UNDECLARED",
                            format!(
                                "{owner:?} rule branch {index} writes undeclared {} feature {name:?}",
                                rule.dim.keyword()
                            ),
                        )
                        .with_sources(vec![DiagnosticSource {
                            owner: owner.clone(),
                            path: Some(format!("{}.{}", rule.dim.keyword(), name)),
                            location,
                        }]),
                    );
                    continue;
                };
                let literal = rhs
                    .split_once(" / ")
                    .map(|(value, _)| value)
                    .unwrap_or(rhs)
                    .trim();
                if literal.starts_with('$')
                    || literal.starts_with("unify(")
                    || literal.starts_with("require(")
                {
                    continue;
                }
                if !declaration.values.iter().any(|value| value == literal) {
                    report.push(
                        Diagnostic::new(
                            Severity::Error,
                            "FEATURE_RULE_VALUE_OUT_OF_DOMAIN",
                            format!(
                                "{owner:?} rule writes {literal:?} outside enum({}) for {}.{name}",
                                declaration.values.join(", "),
                                rule.dim.keyword(),
                            ),
                        )
                        .with_sources(vec![DiagnosticSource {
                            owner: owner.clone(),
                            path: Some(format!("{}.{}", rule.dim.keyword(), name)),
                            location,
                        }]),
                    );
                }
            }
        }

        let role_declarations = effective
            .items
            .iter()
            .filter_map(|item| match item {
                SignItem::RoleDecl(role) => Some((role.name.clone(), role)),
                _ => None,
            })
            .collect::<BTreeMap<_, _>>();
        for expression in effective.items.iter().filter_map(|item| match item {
            SignItem::RoleExpression(expression) => Some(expression),
            _ => None,
        }) {
            if !role_declarations.contains_key(&expression.name) {
                report.push(
                    Diagnostic::new(
                        Severity::Error,
                        "ROLE_EXPRESSION_UNDECLARED",
                        format!(
                            "{owner:?} assigns undeclared semantic role {:?} with a typed case",
                            expression.name
                        ),
                    )
                    .with_sources(vec![DiagnosticSource {
                        owner: owner.clone(),
                        path: Some(format!("sem.roles.{}", expression.name)),
                        location: expression.source,
                    }]),
                );
            }
            let Expression::Case(_) = &expression.expression else {
                report.push(Diagnostic::new(
                    Severity::Error,
                    "ROLE_EXPRESSION_NOT_CASE",
                    format!("{owner:?} role expression must contain a typed case"),
                ));
                continue;
            };
            let mut leaves = Vec::new();
            expression_leaves(&expression.expression, &mut leaves);
            for leaf in leaves {
                if let Expression::Slot(slot) = leaf {
                    if !slots.iter().any(|candidate| &candidate.name == slot) {
                        report.push(
                            Diagnostic::new(
                                Severity::Error,
                                "ROLE_EXPRESSION_UNKNOWN_SLOT",
                                format!(
                                    "{owner:?} role {:?} case returns unknown slot {slot:?}",
                                    expression.name
                                ),
                            )
                            .with_sources(vec![DiagnosticSource {
                                owner: owner.clone(),
                                path: Some(format!("sem.roles.{}", expression.name)),
                                location: expression.source,
                            }]),
                        );
                    }
                }
            }
        }
        for role in role_declarations.values() {
            // `[*]` 不指名任何 trait,無存在性可驗。
            if let Some(category) = role.constraint.category() {
                let abstract_here = type_param_scopes
                    .get(&owner)
                    .is_some_and(|params| params.contains_key(category));
                if !registry.has_type(category) && !abstract_here {
                    report.push(
                        Diagnostic::new(
                            Severity::Error,
                            "ROLE_UNKNOWN_CONSTRAINT",
                            format!(
                                "{owner:?} role {:?} requires unknown trait {:?}{}",
                                role.name,
                                category,
                                registry.missing_name_hint(category)
                            ),
                        )
                        .with_sources(vec![DiagnosticSource {
                            owner: owner.clone(),
                            path: Some(format!("sem.roles.{}", role.name)),
                            location: role.source,
                        }]),
                    );
                }
            }
        }
        for binding in effective.items.iter().filter_map(|item| match item {
            SignItem::RoleBinding(binding) => Some(binding),
            _ => None,
        }) {
            if !role_declarations.contains_key(&binding.name) {
                report.push(Diagnostic::new(
                    Severity::Error,
                    "ROLE_UNDECLARED",
                    format!("{owner:?} binds undeclared role {:?}", binding.name),
                ));
            }
            if !slots.iter().any(|slot| slot.name == binding.slot) {
                report.push(Diagnostic::new(
                    Severity::Error,
                    "ROLE_UNKNOWN_SLOT",
                    format!(
                        "{owner:?} role {:?} binds unknown slot {:?}",
                        binding.name, binding.slot
                    ),
                ));
            }
        }

        // §10.3 義項網絡:義項名在一個 sign 內唯一;衍生邊兩端都必須是已宣告的義項
        // (不默默略過——否則 lexicalize_sense/derive_sense 會作用在幽靈節點上)。
        // 注意:`effective` 已依名字合併義項(本地覆寫繼承是**功能**),故重複宣告
        // 的偵測放在 `validate_defs_and_rules` 看**原始** items 之處。
        let sense_names: Vec<&str> = effective
            .items
            .iter()
            .filter_map(|item| match item {
                SignItem::Sense(sense) => Some(sense.name.as_str()),
                _ => None,
            })
            .collect();
        for edge in effective.items.iter().filter_map(|item| match item {
            SignItem::SenseEdge(edge) => Some(edge),
            _ => None,
        }) {
            for (role, name) in [("to", &edge.to), ("from", &edge.from)] {
                if !sense_names.contains(&name.as_str()) {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "SENSE_EDGE_UNKNOWN",
                        format!("{owner:?} sense edge {role} refers to undeclared sense {name:?}"),
                    ));
                }
            }
            if edge.to == edge.from {
                report.push(Diagnostic::new(
                    Severity::Error,
                    "SENSE_EDGE_SELF",
                    format!("{owner:?} sense edge derives {:?} from itself", edge.to),
                ));
            }
        }

        // B2:純規則分支的 base 是 sign 的深層形。`effective` 已含繼承,故這裡
        // 看到的就是分支實際拿得到的東西。
        let has_deep_template = effective
            .items
            .iter()
            .any(|item| matches!(item, SignItem::Def(def) if def.path == "phon"));
        for realization in effective.items.iter().filter_map(|item| match item {
            SignItem::Realization(realization) => Some(realization),
            _ => None,
        }) {
            // `REALIZATION_EMPTY` 已刪:`Realization.expression` 不再是 `Option`,
            // 空 realization 由 parser 擋下(2026-08-18),型別上不可能到這裡。
            {
                let case = &realization.expression;
                if case.branches.is_empty() {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "CASE_EMPTY",
                        format!("{owner:?} has an empty phon case"),
                    ));
                }
                if let Some(scrutinee) = &case.scrutinee {
                    if let Err(error) = reference::parse(&reference::SCRUTINEE, scrutinee) {
                        report.push(Diagnostic::new(
                            Severity::Error,
                            "CASE_INVALID_SCRUTINEE",
                            format!("{owner:?} phon case scrutinee {scrutinee:?}: {error}"),
                        ));
                    } else if let Some(slot) = scrutinee_slot(scrutinee) {
                        if !slots.iter().any(|candidate| candidate.name == slot) {
                            report.push(Diagnostic::new(
                                Severity::Error,
                                "CASE_UNKNOWN_SLOT",
                                format!("{owner:?} phon case reads unknown slot {slot:?}"),
                            ));
                        }
                    }
                }
                for branch in &case.branches {
                    let mut pending = vec![&branch.result];
                    while let Some(result) = pending.pop() {
                        let template = match result {
                            Expression::PhonTemplate(template) => template,
                            Expression::PhonInterpolation(_) => continue,
                            Expression::ImplicitBase => continue,
                            Expression::Case(nested) => {
                                pending.extend(nested.branches.iter().map(|branch| &branch.result));
                                continue;
                            }
                            // P93:分支 body = phon block body。其中的深層模板(若有)
                            // 照樣受底下的 `/…/` 與插值檢查;純規則分支沒有模板可檢,
                            // 其 base 是 sign 的深層形(缺了由 B2 的診斷接手)。
                            fragment @ Expression::DimFragment { dim: Dim::Phon, .. } => {
                                match fragment.phon_base_template() {
                                    Some(template) => template,
                                    None => {
                                        if !has_deep_template {
                                            report.push(Diagnostic::new(
                                                Severity::Error,
                                                "REALIZATION_RULE_WITHOUT_BASE",
                                                format!(
                                                    "{owner:?} phon case branch carries rules but \
                                                     has no base: the sign declares no `phon:` \
                                                     `/…/` template for them to change"
                                                ),
                                            ));
                                        }
                                        continue;
                                    }
                                }
                            }
                            _ => {
                                report.push(Diagnostic::new(
                                    Severity::Error,
                                    "CASE_BRANCH_TYPE_MISMATCH",
                                    format!("{owner:?} phon case branch does not return Phon"),
                                ));
                                continue;
                            }
                        };
                        // G3 終局收縮:realization 只留受範疇條件控制的規則。語序由 Sign
                        // 的深層模板承擔(P94),詞位內替換由 Paradigm 承擔(D5 補裁)。
                        // 英文庫與教學語料遷移完成前先以 Warning 提示,模板分支照舊求值。
                        report.push(Diagnostic::new(
                            Severity::Warning,
                            "REALIZATION_TEMPLATE_FORBIDDEN",
                            format!(
                                "{owner:?} realization branch returns the template {template:?}; \
                                 realization branches may carry only rules. Keep word order in \
                                 the Sign's own `phon:` template and select stored forms through \
                                 a Paradigm"
                            ),
                        ));
                        let inner = template
                            .strip_prefix('/')
                            .and_then(|value| value.strip_suffix('/'));
                        if inner.is_none() {
                            report.push(Diagnostic::new(
                                Severity::Error,
                                "REALIZATION_INVALID_TEMPLATE",
                                format!(
                                    "{owner:?} phon case must return a complete `/.../` template"
                                ),
                            ));
                            continue;
                        }
                        let Some(inner) = inner else {
                            continue;
                        };
                        if let Some((left, right)) = fused_reference_pair(inner) {
                            report.push(Diagnostic::new(
                                Severity::Warning,
                                "TEMPLATE_ADJACENT_SLOTS_FUSED",
                                format!(
                                    "{owner:?} template puts {left:?} and {right:?} side by side \
                                     with nothing between them — they fuse into one morph. If they \
                                     are two morphemes, write `+` between them (P96)"
                                ),
                            ));
                        }
                        match template_references(inner) {
                            Ok(references) => {
                                for reference in references {
                                    if !slots.iter().any(|slot| slot.name == reference) {
                                        report.push(Diagnostic::new(
                                            Severity::Error,
                                            "REALIZATION_UNKNOWN_SLOT",
                                            format!("{owner:?} realization refers to unknown slot {reference:?}"),
                                        ));
                                    }
                                }
                            }
                            Err(error) => report.push(Diagnostic::new(
                                Severity::Error,
                                "REALIZATION_INVALID_TEMPLATE",
                                format!("{owner:?} realization template: {error}"),
                            )),
                        }
                    }
                }
            }
        }
    }
}
