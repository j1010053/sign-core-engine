//! Authoring catalog, validation, and primitive lowering.
//! Debug: set `CONLANG_LOG=app::ipc::authoring=debug` in the host.

use crate::ipc::model::{authoring_revision, ui_error, BodyItemInput, StructuredEdit, UiError};
use crate::wire::{
    AuthoringCatalogV1, AuthoringChoiceV1, AuthoringFieldV1, AuthoringMoveOptionV1,
    AuthoringNodeV1, AuthoringSignV1, AuthoringTraitV1, UI_SCHEMA_V1,
};
use conlang_changeset::{
    apply_edit, apply_edit_with_packages, change_set_prelude, change_set_prelude_with_packages,
    source_node_snapshots, stable_node_selector, Anchor, NodeSnapshot, PrimitiveEdit,
    UnresolvedChangeSet,
};
use conlang_language::{
    compile_document_with_packages, AddressSegment, LanguageDocument, LibrarySpec,
    NodeId as SourceNodeId, NodeKind, NodeRef, ResolvedPackages,
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn ensure_authoring_revision(
    document: &LanguageDocument,
    expected: &str,
) -> Result<(), UiError> {
    conlang_observability::trace_entry!("app::ipc::authoring", "ensure_authoring_revision");
    if authoring_revision(document)? != expected {
        return Err(ui_error(
            "APP_AUTHORING_STALE",
            "the structured editor is stale; refresh its targets and try again",
        ));
    }
    Ok(())
}

pub(crate) fn source_kind(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Pass => "pass",
        NodeKind::Language => "language",
        NodeKind::DslDeclaration => "dsl_declaration",
        NodeKind::Distribution => "distribution",
        NodeKind::Trait => "trait",
        NodeKind::Paradigm => "paradigm",
        NodeKind::Sign => "sign",
        NodeKind::Block => "block",
        NodeKind::TraitUse => "trait_use",
        NodeKind::Belongs => "belongs",
        NodeKind::Slot => "slot",
        NodeKind::SlotMap => "slot_map",
        NodeKind::FeatureDeclaration => "feature_declaration",
        NodeKind::FeatureValue => "feature_value",
        NodeKind::SlotFeatureBinding => "slot_feature_binding",
        NodeKind::RoleDeclaration => "role",
        NodeKind::RoleBinding => "role_binding",
        NodeKind::Sense => "sense",
        NodeKind::SenseEdge => "sense_edge",
        NodeKind::FeatureRule => "feature_rule",
        NodeKind::Definition => "definition",
        NodeKind::Rule => "rule",
        NodeKind::RuleElseBranch => "else",
        NodeKind::RuleThenBranch => "then",
        NodeKind::PhonStatement => "phon_statement",
        NodeKind::PhonBlockNode => "phon_block",
        NodeKind::Application => "application",
        NodeKind::Case => "case",
        NodeKind::CaseBranch => "case_branch",
        NodeKind::Constraint => "constraint",
        NodeKind::PhonPart => "phon_part",
    }
}

pub(crate) fn path_component(snapshot: &NodeSnapshot) -> String {
    match snapshot.kind {
        NodeKind::Language => "Language".to_owned(),
        NodeKind::Sign => snapshot
            .value
            .replace("Sign(name=", "sign ")
            .replace(')', ""),
        NodeKind::Trait => snapshot
            .value
            .split(",global=")
            .next()
            .unwrap_or(&snapshot.value)
            .replace("Trait(name=", "trait ")
            .replace(')', ""),
        NodeKind::Paradigm => snapshot
            .value
            .replace("Paradigm(name=", "paradigm ")
            .replace(')', ""),
        _ => format!("{} · {}", source_kind(snapshot.kind), snapshot.value),
    }
}

pub(crate) fn snapshot_path(
    id: &SourceNodeId,
    snapshots: &BTreeMap<SourceNodeId, NodeSnapshot>,
    cache: &mut BTreeMap<SourceNodeId, String>,
) -> String {
    conlang_observability::trace_entry!("app::ipc::authoring", "snapshot_path");
    if let Some(path) = cache.get(id) {
        return path.clone();
    }
    let Some(snapshot) = snapshots.get(id) else {
        return id.to_string();
    };
    let component = path_component(snapshot);
    let path = match snapshot.parent.as_ref() {
        None => component,
        Some(parent) => {
            let parent_path = snapshot_path(parent, snapshots, cache);
            if parent_path == "Language" {
                component
            } else {
                format!("{parent_path} › {component}")
            }
        }
    };
    cache.insert(id.clone(), path.clone());
    path
}

pub(crate) fn choice(value: impl Into<String>, label: impl Into<String>) -> AuthoringChoiceV1 {
    AuthoringChoiceV1 {
        value: value.into(),
        label: label.into(),
    }
}

pub(crate) fn field(
    name: &str,
    label: &str,
    control: &str,
    choices: Vec<AuthoringChoiceV1>,
) -> AuthoringFieldV1 {
    AuthoringFieldV1 {
        name: name.to_owned(),
        label: label.to_owned(),
        control: control.to_owned(),
        choices,
    }
}

pub(crate) fn update_fields(
    kind: NodeKind,
    categories: &[AuthoringChoiceV1],
) -> Vec<AuthoringFieldV1> {
    let boolean = || vec![choice("true", "True"), choice("false", "False")];
    let dimensions = || {
        vec![
            choice("phon", "Phon"),
            choice("syn", "Syn"),
            choice("sem", "Sem"),
            choice("prag", "Prag"),
        ]
    };
    let stages = || {
        vec![
            choice("stem", "Stem"),
            choice("word", "Word"),
            choice("phrase", "Phrase"),
        ]
    };
    match kind {
        NodeKind::Sign | NodeKind::Paradigm => {
            vec![field("name", "Name", "text", Vec::new())]
        }
        NodeKind::Trait => vec![
            field("name", "Name", "text", Vec::new()),
            field("global", "Global", "boolean", boolean()),
            field("marker", "Marker", "boolean", boolean()),
            field("type_params", "Type parameters", "text", Vec::new()),
        ],
        NodeKind::Definition => vec![
            field("path", "Path", "text", Vec::new()),
            field("value", "Value", "text", Vec::new()),
        ],
        NodeKind::FeatureValue => vec![field("value", "Value", "text", Vec::new())],
        NodeKind::Rule | NodeKind::FeatureRule => vec![
            field("body", "Body", "textarea", Vec::new()),
            field("stage", "Stage", "choice", stages()),
            field("dim", "Dimension", "choice", dimensions()),
            field("propagate", "Propagate", "boolean", boolean()),
        ],
        NodeKind::RuleElseBranch | NodeKind::RuleThenBranch | NodeKind::PhonStatement => {
            vec![field("body", "Body", "textarea", Vec::new())]
        }
        NodeKind::PhonBlockNode => {
            vec![field("propagate", "Propagate", "boolean", boolean())]
        }
        NodeKind::Slot => vec![
            field("name", "Name", "text", Vec::new()),
            field("optional", "Optional", "boolean", boolean()),
        ],
        NodeKind::Belongs => vec![field("target", "Trait", "choice", categories.to_vec())],
        NodeKind::Case => vec![
            field(
                "selection",
                "Selection",
                "choice",
                vec![choice("case", "First match"), choice("when", "Accumulate")],
            ),
            field("match_features", "Match features", "text", Vec::new()),
        ],
        NodeKind::Application => vec![field("application", "Application", "text", Vec::new())],
        NodeKind::CaseBranch => vec![field("condition", "Condition", "text", Vec::new())],
        NodeKind::Sense => vec![field("gloss", "Gloss", "text", Vec::new())],
        NodeKind::SenseEdge => vec![
            field(
                "kind",
                "Kind",
                "choice",
                vec![
                    choice("metaphor", "Metaphor"),
                    choice("metonymy", "Metonymy"),
                    choice("narrow", "Narrow"),
                    choice("broaden", "Broaden"),
                ],
            ),
            field(
                "transparency",
                "Transparency",
                "choice",
                vec![
                    choice("transparent", "Transparent"),
                    choice("opaque", "Opaque"),
                ],
            ),
        ],
        _ => Vec::new(),
    }
}

pub(crate) fn structurally_deletable(snapshot: &NodeSnapshot) -> bool {
    match snapshot.address.0.last() {
        None => false,
        Some(
            AddressSegment::CaseExpression
            | AddressSegment::CaseResult
            | AddressSegment::ApplicationCallee
            | AddressSegment::ApplicationArguments(_),
        ) => false,
        Some(_) => true,
    }
}

pub(crate) fn structurally_movable(snapshot: &NodeSnapshot) -> bool {
    matches!(
        snapshot.address.0.last(),
        Some(
            AddressSegment::DslDeclarations(_)
                | AddressSegment::Distribution(_)
                | AddressSegment::Traits(_)
                | AddressSegment::Paradigms(_)
                | AddressSegment::Signs(_)
                | AddressSegment::Blocks(_)
                | AddressSegment::Items(_)
                | AddressSegment::RuleElse(_)
                | AddressSegment::RuleThen(_)
                | AddressSegment::PhonLeaf(_)
                | AddressSegment::PhonThen(_)
                | AddressSegment::PhonElse(_)
                | AddressSegment::CaseBranches(_)
        )
    )
}

pub(crate) fn is_body_item(kind: NodeKind) -> bool {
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
            | NodeKind::Sense
            | NodeKind::SenseEdge
            | NodeKind::FeatureRule
            | NodeKind::Definition
            | NodeKind::Rule
            | NodeKind::Application
            | NodeKind::Case
            | NodeKind::Constraint
    )
}

pub(crate) fn parent_accepts_move(child: NodeKind, parent: NodeKind) -> bool {
    match child {
        NodeKind::DslDeclaration
        | NodeKind::Distribution
        | NodeKind::Trait
        | NodeKind::Paradigm
        | NodeKind::Sign => parent == NodeKind::Language,
        NodeKind::Block => parent == NodeKind::Trait,
        kind if is_body_item(kind) => {
            matches!(
                parent,
                NodeKind::Sign | NodeKind::Block | NodeKind::CaseBranch
            )
        }
        NodeKind::RuleElseBranch => matches!(parent, NodeKind::Rule | NodeKind::FeatureRule),
        NodeKind::RuleThenBranch => matches!(parent, NodeKind::Rule | NodeKind::FeatureRule),
        NodeKind::PhonStatement | NodeKind::PhonBlockNode => matches!(
            parent,
            NodeKind::Rule | NodeKind::FeatureRule | NodeKind::PhonBlockNode
        ),
        NodeKind::CaseBranch => parent == NodeKind::Case,
        _ => false,
    }
}

pub(crate) fn build_authoring_catalog(
    document: &LanguageDocument,
    libraries: &LibrarySpec,
    packages: Option<&ResolvedPackages>,
) -> Result<AuthoringCatalogV1, UiError> {
    conlang_observability::trace_entry!("app::ipc::authoring", "build_authoring_catalog");
    let revision = authoring_revision(document)?;
    let legacy_packages = if packages.is_none() {
        Some(
            conlang_language::library::embedded_catalog()
                .and_then(|catalog| catalog.resolve_legacy(libraries))
                .map_err(UiError::of)?,
        )
    } else {
        None
    };
    let packages = packages
        .or(legacy_packages.as_ref())
        .expect("legacy packages are resolved above");
    compile_document_with_packages(document, packages).map_err(UiError::of)?;

    let mut traits_by_name = BTreeMap::new();
    for item in packages
        .selection
        .standard
        .traits
        .iter()
        .chain(packages.selection.overlay.traits.iter())
    {
        traits_by_name.insert(
            item.name.clone(),
            AuthoringTraitV1 {
                name: item.name.clone(),
                global: item.global,
                blocks: item.blocks.len(),
                source: "library".to_owned(),
                selector: None,
            },
        );
    }
    for item in &document.language().traits {
        traits_by_name.insert(
            item.name.clone(),
            AuthoringTraitV1 {
                name: item.name.clone(),
                global: item.global,
                blocks: item.blocks.len(),
                source: "local".to_owned(),
                selector: document
                    .ref_for_trait(&item.name)
                    .map(|reference| stable_node_selector(&reference)),
            },
        );
    }
    let traits = traits_by_name.into_values().collect::<Vec<_>>();
    let categories = traits
        .iter()
        .filter(|item| !item.global)
        .map(|item| choice(item.name.clone(), item.name.clone()))
        .collect::<Vec<_>>();

    let snapshot_values = source_node_snapshots(document);
    let snapshots = snapshot_values
        .iter()
        .cloned()
        .map(|snapshot| (snapshot.id.clone(), snapshot))
        .collect::<BTreeMap<_, _>>();
    let selectors = snapshot_values
        .iter()
        .map(|snapshot| {
            (
                snapshot.id.clone(),
                stable_node_selector(&NodeRef::new(snapshot.id.clone(), snapshot.kind)),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let mut path_cache = BTreeMap::new();
    let paths = snapshot_values
        .iter()
        .map(|snapshot| {
            (
                snapshot.id.clone(),
                snapshot_path(&snapshot.id, &snapshots, &mut path_cache),
            )
        })
        .collect::<BTreeMap<_, _>>();

    let nodes = snapshot_values
        .iter()
        .map(|snapshot| AuthoringNodeV1 {
            selector: selectors[&snapshot.id].clone(),
            parent: snapshot
                .parent
                .as_ref()
                .and_then(|parent| selectors.get(parent).cloned()),
            kind: source_kind(snapshot.kind).to_owned(),
            path: paths[&snapshot.id].clone(),
            summary: snapshot.value.clone(),
            deletable: structurally_deletable(snapshot),
            movable: structurally_movable(snapshot),
            fields: update_fields(snapshot.kind, &categories),
        })
        .collect::<Vec<_>>();

    let signs = document
        .language()
        .signs
        .iter()
        .filter_map(|sign| {
            document
                .ref_for_sign(&sign.name)
                .map(|reference| AuthoringSignV1 {
                    name: sign.name.clone(),
                    selector: stable_node_selector(&reference),
                })
        })
        .collect::<Vec<_>>();
    let rule_homes = document
        .language()
        .traits
        .iter()
        .filter(|item| item.global)
        .map(|item| choice(item.name.clone(), item.name.clone()))
        .collect::<Vec<_>>();
    let body_containers = snapshot_values
        .iter()
        .filter(|snapshot| matches!(snapshot.kind, NodeKind::Sign | NodeKind::Block))
        .map(|snapshot| choice(selectors[&snapshot.id].clone(), paths[&snapshot.id].clone()))
        .collect::<Vec<_>>();

    Ok(AuthoringCatalogV1 {
        schema: UI_SCHEMA_V1.to_owned(),
        revision,
        nodes,
        signs,
        traits,
        rule_homes,
        body_containers,
    })
}

pub(crate) fn authored_identifier(value: &str, label: &str) -> Result<String, UiError> {
    conlang_observability::trace_entry!("app::ipc::authoring", "authored_identifier");
    let value = value.trim();
    if value.is_empty()
        || value.contains(char::is_whitespace)
        || !value
            .chars()
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-'))
    {
        return Err(ui_error(
            "APP_AUTHORING_INPUT",
            format!("{label} must be a single identifier"),
        ));
    }
    Ok(value.to_owned())
}

pub(crate) fn authored_line(
    value: &str,
    label: &str,
    allow_empty: bool,
) -> Result<String, UiError> {
    conlang_observability::trace_entry!("app::ipc::authoring", "authored_line");
    let value = value.trim();
    if value.contains('\r') || value.contains('\n') || (!allow_empty && value.is_empty()) {
        return Err(ui_error(
            "APP_AUTHORING_INPUT",
            format!("{label} must be a single non-empty line"),
        ));
    }
    Ok(value.to_owned())
}

pub(crate) fn authored_dim(value: &str) -> Result<String, UiError> {
    conlang_observability::trace_entry!("app::ipc::authoring", "authored_dim");
    let value = value.trim();
    if matches!(value, "phon" | "syn" | "sem" | "prag") {
        Ok(value.to_owned())
    } else {
        Err(ui_error(
            "APP_AUTHORING_INPUT",
            "dimension must be phon, syn, sem, or prag",
        ))
    }
}

pub(crate) fn authored_stage(value: &str) -> Result<String, UiError> {
    conlang_observability::trace_entry!("app::ipc::authoring", "authored_stage");
    let value = value.trim();
    if matches!(value, "stem" | "word" | "phrase") {
        Ok(value.to_owned())
    } else {
        Err(ui_error(
            "APP_AUTHORING_INPUT",
            "stage must be stem, word, or phrase",
        ))
    }
}

pub(crate) fn quoted_change_value(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\\\""))
}

pub(crate) fn indent_lines(value: &str, spaces: usize) -> String {
    let indent = " ".repeat(spaces);
    value
        .lines()
        .map(|line| format!("{indent}{line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn resolve_authoring_statement(
    document: &LanguageDocument,
    libraries: &LibrarySpec,
    packages: Option<&ResolvedPackages>,
    _namespace: &str,
    operation: &str,
) -> Result<Vec<PrimitiveEdit>, UiError> {
    conlang_observability::trace_entry!("app::ipc::authoring", "resolve_authoring_statement");
    // Resolution itself forks its base document. Reusing the real pending
    // namespace against a pending preview would therefore collide with the
    // allocator that the earlier statements already installed. This
    // deterministic scratch namespace exists only while lowering the one UI
    // operation; the returned PrimitiveEdits are staged and replayed under the
    // real pending namespace below.
    let namespace = format!("ui:authoring:{}", authoring_revision(document)?);
    let mut source = match packages {
        Some(packages) => change_set_prelude_with_packages(document, packages, &namespace),
        None => change_set_prelude(document, libraries, &namespace),
    }
    .map_err(UiError::of)?;
    source.push_str("\n    #0:\n");
    source.push_str(&indent_lines(operation, 8));
    source.push('\n');
    let change_set = UnresolvedChangeSet::parse(&source).map_err(UiError::of)?;
    let resolved = match packages {
        Some(packages) => change_set.resolve_packages(document, packages),
        None => change_set.resolve(document, libraries),
    }
    .map_err(UiError::of)?;
    let statement = resolved.statements.into_iter().next().ok_or_else(|| {
        ui_error(
            "APP_AUTHORING_EMPTY",
            "the structured operation produced no statement",
        )
    })?;
    if statement.edits.is_empty() {
        return Err(ui_error(
            "APP_AUTHORING_EMPTY",
            "the structured operation produced no primitive edits",
        ));
    }
    Ok(statement.edits)
}

pub(crate) fn catalog_node<'a>(
    catalog: &'a AuthoringCatalogV1,
    selector: &str,
) -> Result<&'a AuthoringNodeV1, UiError> {
    conlang_observability::trace_entry!("app::ipc::authoring", "catalog_node");
    catalog
        .nodes
        .iter()
        .find(|node| node.selector == selector)
        .ok_or_else(|| {
            ui_error(
                "APP_AUTHORING_TARGET",
                format!("unknown or non-local authoring target {selector:?}"),
            )
        })
}

pub(crate) fn catalog_trait<'a>(
    catalog: &'a AuthoringCatalogV1,
    name: &str,
    allow_global: bool,
) -> Result<&'a AuthoringTraitV1, UiError> {
    conlang_observability::trace_entry!("app::ipc::authoring", "catalog_trait");
    catalog
        .traits
        .iter()
        .find(|item| item.name == name && (allow_global || !item.global))
        .ok_or_else(|| {
            ui_error(
                "APP_AUTHORING_TRAIT",
                format!("unknown or invalid trait {name:?}"),
            )
        })
}

pub(crate) fn insert_operation(container: &str, fragment: &str) -> String {
    format!(
        "insert into {container} at end:\n{}",
        indent_lines(fragment, 4)
    )
}

pub(crate) fn structured_operation(
    document: &LanguageDocument,
    catalog: &AuthoringCatalogV1,
    edit: &StructuredEdit,
) -> Result<String, UiError> {
    conlang_observability::trace_entry!("app::ipc::authoring", "structured_operation");
    let root = stable_node_selector(&document.root_ref());
    match edit {
        StructuredEdit::InsertSign {
            name,
            belongs,
            phon,
            gloss,
        } => {
            let name = authored_identifier(name, "sign name")?;
            let mut fragment = format!("sign {name}:");
            let mut seen = BTreeSet::new();
            for belongs in belongs {
                let belongs = authored_identifier(belongs, "belongs target")?;
                catalog_trait(catalog, &belongs, false)?;
                if seen.insert(belongs.clone()) {
                    fragment.push_str(&format!("\n    belongs {belongs}"));
                }
            }
            if let Some(phon) = phon.as_deref().filter(|value| !value.trim().is_empty()) {
                let phon = authored_line(phon, "underlying phon", false)?;
                if phon.contains('/') {
                    return Err(ui_error(
                        "APP_AUTHORING_INPUT",
                        "underlying phon must not contain `/` delimiters",
                    ));
                }
                fragment.push_str(&format!("\n    phon:\n        /{phon}/"));
            }
            if let Some(gloss) = gloss.as_deref().filter(|value| !value.trim().is_empty()) {
                let gloss = authored_line(gloss, "core gloss", false)?;
                fragment.push_str(&format!(
                    "\n    sem:\n        senses:\n            core = {gloss}"
                ));
            }
            Ok(insert_operation(&root, &fragment))
        }
        StructuredEdit::InsertTrait {
            name,
            global,
            parent,
        } => {
            let name = authored_identifier(name, "trait name")?;
            let mut fragment = format!("{}trait {name}:", if *global { "global " } else { "" });
            if let Some(parent) = parent.as_deref().filter(|value| !value.trim().is_empty()) {
                let parent = authored_identifier(parent, "parent trait")?;
                catalog_trait(catalog, &parent, false)?;
                fragment.push_str(&format!("\n    belongs {parent}"));
            }
            Ok(insert_operation(&root, &fragment))
        }
        StructuredEdit::CloneSign { source, name } => {
            if !catalog
                .signs
                .iter()
                .any(|sign| sign.selector == source.as_str())
            {
                return Err(ui_error(
                    "APP_AUTHORING_TARGET",
                    "clone source must be a local sign",
                ));
            }
            let name = authored_identifier(name, "cloned sign name")?;
            Ok(format!("clone {source} as {name}"))
        }
        StructuredEdit::InsertBody { container, body } => {
            if !catalog
                .body_containers
                .iter()
                .any(|choice| choice.value == container.as_str())
            {
                return Err(ui_error(
                    "APP_AUTHORING_TARGET",
                    "body items may be inserted only into a local sign or trait block",
                ));
            }
            let fragment = structured_body_fragment(catalog, body)?;
            Ok(insert_operation(container, &fragment))
        }
        StructuredEdit::Delete { target } => {
            let node = catalog_node(catalog, target)?;
            if !node.deletable {
                return Err(ui_error(
                    "APP_AUTHORING_TARGET",
                    "this node cannot be deleted",
                ));
            }
            Ok(format!("delete {target}"))
        }
        StructuredEdit::Update {
            target,
            field,
            value,
        } => {
            let node = catalog_node(catalog, target)?;
            if !node.fields.iter().any(|candidate| candidate.name == *field) {
                return Err(ui_error(
                    "APP_AUTHORING_FIELD",
                    format!("field {field:?} is not editable on this node"),
                ));
            }
            let value = authored_line(value, "updated value", true)?;
            Ok(format!(
                "update {target}.{field} = {}",
                quoted_change_value(&value)
            ))
        }
        StructuredEdit::Move { target, placement } => {
            let node = catalog_node(catalog, target)?;
            if !node.movable {
                return Err(ui_error(
                    "APP_AUTHORING_TARGET",
                    "this node cannot be moved",
                ));
            }
            catalog_node(catalog, &placement.parent)?;
            let anchor = match placement.position.as_str() {
                "start" | "end" if placement.sibling.is_none() => placement.position.clone(),
                "before" | "after" => {
                    let sibling = placement.sibling.as_deref().ok_or_else(|| {
                        ui_error("APP_AUTHORING_INPUT", "move anchor requires a sibling")
                    })?;
                    catalog_node(catalog, sibling)?;
                    format!("{} {sibling}", placement.position)
                }
                _ => return Err(ui_error("APP_AUTHORING_INPUT", "invalid move placement")),
            };
            Ok(format!("move {target} to {} at {anchor}", placement.parent))
        }
    }
}

pub(crate) fn structured_body_fragment(
    catalog: &AuthoringCatalogV1,
    body: &BodyItemInput,
) -> Result<String, UiError> {
    conlang_observability::trace_entry!("app::ipc::authoring", "structured_body_fragment");
    match body {
        BodyItemInput::Belongs { trait_name } => {
            let name = authored_identifier(trait_name, "belongs target")?;
            catalog_trait(catalog, &name, false)?;
            Ok(format!("belongs {name}"))
        }
        BodyItemInput::TraitUse { trait_name } => {
            let name = authored_identifier(trait_name, "trait use")?;
            let item = catalog_trait(catalog, &name, false)?;
            if item.blocks > 1 {
                Ok((0..item.blocks)
                    .map(|block| format!("{name}[{block}]"))
                    .collect::<Vec<_>>()
                    .join("\n"))
            } else {
                Ok(name)
            }
        }
        BodyItemInput::Slot {
            name,
            constraint,
            optional,
        } => {
            let name = authored_identifier(name, "slot name")?;
            let constraint = constraint.trim();
            let constraint = if constraint == "*" {
                "*".to_owned()
            } else {
                let constraint = authored_identifier(constraint, "slot constraint")?;
                catalog_trait(catalog, &constraint, false)?;
                constraint
            };
            Ok(format!(
                "syn:\n    slots:\n        {name} [{constraint}]{}",
                if *optional { "?" } else { "" }
            ))
        }
        BodyItemInput::Feature {
            dim,
            name,
            enum_values,
            value,
        } => {
            let dim = authored_dim(dim)?;
            if dim == "phon" {
                return Err(ui_error(
                    "APP_AUTHORING_INPUT",
                    "feature declarations are supported only in syn, sem, or prag",
                ));
            }
            let name = authored_identifier(name, "feature name")?;
            let values = enum_values
                .iter()
                .map(|item| authored_identifier(item, "feature enum value"))
                .collect::<Result<Vec<_>, _>>()?;
            let value = value.trim();
            if values.is_empty() && value.is_empty() {
                return Err(ui_error(
                    "APP_AUTHORING_INPUT",
                    "feature needs an enum declaration, an assignment, or both",
                ));
            }
            let mut entries = Vec::new();
            if !values.is_empty() {
                entries.push(format!("{name} = enum({})", values.join(", ")));
            }
            if !value.is_empty() {
                let value = authored_identifier(value, "feature value")?;
                if !values.is_empty() && !values.contains(&value) {
                    return Err(ui_error(
                        "APP_AUTHORING_INPUT",
                        format!("feature value {value:?} is not in the declared enum"),
                    ));
                }
                entries.push(format!("{name} = {value}"));
            }
            Ok(format!(
                "{dim}:\n    feature:\n{}",
                indent_lines(&entries.join("\n"), 8)
            ))
        }
        BodyItemInput::Sense { name, gloss } => {
            let name = authored_identifier(name, "sense name")?;
            let gloss = authored_line(gloss, "sense gloss", false)?;
            Ok(format!("sem:\n    senses:\n        {name} = {gloss}"))
        }
        BodyItemInput::Phon { form } => {
            let form = authored_line(form, "underlying phon", false)?;
            if form.contains('/') {
                return Err(ui_error(
                    "APP_AUTHORING_INPUT",
                    "underlying phon must not contain `/` delimiters",
                ));
            }
            Ok(format!("phon:\n    /{form}/"))
        }
        BodyItemInput::Definition { dim, path, value } => {
            let dim = authored_dim(dim)?;
            if dim == "phon" {
                return Err(ui_error(
                    "APP_AUTHORING_INPUT",
                    "use the dedicated underlying-phon form for phon definitions",
                ));
            }
            let path = authored_line(path, "definition path", false)?;
            let value = authored_line(value, "definition value", false)?;
            Ok(format!("{dim}:\n    {path} = {value}"))
        }
        BodyItemInput::Rule {
            dim,
            body,
            name,
            stage,
        } => {
            let dim = authored_dim(dim)?;
            let body = authored_line(body, "rule body", false)?;
            let stage = authored_stage(stage)?;
            let name = name
                .as_deref()
                .filter(|value| !value.trim().is_empty())
                .map(|value| authored_identifier(value, "rule name"))
                .transpose()?;
            Ok(format!(
                "{dim}:\n    {body}{} @stage {stage}",
                name.map(|name| format!(" @name {name}"))
                    .unwrap_or_default()
            ))
        }
    }
}

pub(crate) fn reference_for_selector(
    document: &LanguageDocument,
    selector: &str,
) -> Option<NodeRef> {
    source_node_snapshots(document)
        .into_iter()
        .find_map(|snapshot| {
            let reference = NodeRef::new(snapshot.id, snapshot.kind);
            (stable_node_selector(&reference) == selector).then_some(reference)
        })
}

pub(crate) fn legal_move_options(
    document: &LanguageDocument,
    libraries: &LibrarySpec,
    packages: Option<&ResolvedPackages>,
    catalog: &AuthoringCatalogV1,
    target: &str,
) -> Result<Vec<AuthoringMoveOptionV1>, UiError> {
    conlang_observability::trace_entry!("app::ipc::authoring", "legal_move_options");
    let target_node = catalog_node(catalog, target)?;
    if !target_node.movable {
        return Err(ui_error(
            "APP_AUTHORING_TARGET",
            "this node cannot be moved",
        ));
    }
    let target_ref = reference_for_selector(document, target).ok_or_else(|| {
        ui_error(
            "APP_AUTHORING_TARGET",
            "the move target no longer exists in the preview",
        )
    })?;
    let snapshots = source_node_snapshots(document);
    let labels = catalog
        .nodes
        .iter()
        .map(|node| (node.selector.as_str(), node.path.as_str()))
        .collect::<BTreeMap<_, _>>();
    let mut outcomes = BTreeSet::new();
    let mut options = Vec::new();

    for parent in &snapshots {
        if !parent_accepts_move(target_ref.expected, parent.kind) {
            continue;
        }
        let parent_ref = NodeRef::new(parent.id.clone(), parent.kind);
        let parent_selector = stable_node_selector(&parent_ref);
        let mut anchors = vec![("start", None, Anchor::Start), ("end", None, Anchor::End)];
        for sibling in snapshots.iter().filter(|candidate| {
            candidate.parent.as_ref() == Some(&parent.id) && candidate.id != target_ref.id
        }) {
            let sibling_ref = NodeRef::new(sibling.id.clone(), sibling.kind);
            let sibling_selector = stable_node_selector(&sibling_ref);
            anchors.push((
                "before",
                Some(sibling_selector.clone()),
                Anchor::Before(sibling_ref.clone()),
            ));
            anchors.push(("after", Some(sibling_selector), Anchor::After(sibling_ref)));
        }
        for (position, sibling, anchor) in anchors {
            let edit = PrimitiveEdit::Move {
                node: target_ref.clone(),
                new_parent: parent_ref.clone(),
                anchor,
            };
            let outcome = match packages {
                Some(packages) => apply_edit_with_packages(document, edit, packages),
                None => apply_edit(document, edit, libraries),
            };
            let Ok(outcome) = outcome else {
                continue;
            };
            if outcome.record.diff.entries.is_empty() {
                continue;
            }
            let fingerprint = authoring_revision(&outcome.document)?;
            if !outcomes.insert(fingerprint) {
                continue;
            }
            let parent_label = labels
                .get(parent_selector.as_str())
                .copied()
                .unwrap_or(parent_selector.as_str());
            let label = match sibling.as_deref() {
                Some(sibling) => format!(
                    "{} {} / {parent_label}",
                    position,
                    labels.get(sibling).copied().unwrap_or(sibling)
                ),
                None => format!("{position} / {parent_label}"),
            };
            options.push(AuthoringMoveOptionV1 {
                parent: parent_selector.clone(),
                parent_label: parent_label.to_owned(),
                position: position.to_owned(),
                sibling,
                label,
            });
        }
    }
    options.sort_by(|left, right| left.label.cmp(&right.label));
    Ok(options)
}
