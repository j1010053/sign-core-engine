//! Debug this module with `CONLANG_LOG=app::preview=debug`; logs go to the host subscriber.
//! Read-only authoring preview: source -> compiler -> complete derivation -> observations.
//! No source mutation, stored surfaces, historical steps, or teaching-specific names.
use conlang_language::construction::{SlotFiller, SlotMap};
use conlang_language::sem::SemNode;
use conlang_language::{compile_system, DerivationContext, Language, SystemDerivation};
use std::collections::BTreeMap;

/// A reusable invocation, applied identically to both versions of a source file.
#[derive(Debug, Clone)]
pub struct PreviewRequest {
    pub sign: String,
    pub slots: Vec<(String, String)>,
    pub context: DerivationContext,
}

/// Full engine result plus deterministic, readable paths for comparison.
#[derive(Debug)]
pub struct PreviewResult {
    pub derivation: SystemDerivation,
    pub observations: BTreeMap<String, String>,
    pub compilation_diagnostics: Vec<conlang_language::Diagnostic>,
}

#[derive(Debug, thiserror::Error)]
#[error("{stage}: {message}")]
pub struct PreviewError {
    pub stage: &'static str,
    pub message: String,
}

/// Compile fresh on every call; never reuse stale results after a source edit.
pub fn preview(source: &str, request: &PreviewRequest) -> Result<PreviewResult, PreviewError> {
    conlang_observability::trace_entry!("app::preview", "preview");
    let language = Language::parse(source).map_err(|e| PreviewError::at("解析失敗", e))?;
    let system = compile_preview_language(language, None)?;
    preview_system(&system, request)
}

/// Compile author-owned source with either explicit resolved packages or default libraries.
pub fn compile_preview_language(
    language: Language,
    packages: Option<&conlang_language::ResolvedPackages>,
) -> Result<conlang_language::CompiledSystem, PreviewError> {
    conlang_observability::trace_entry!("app::preview", "compile_preview_language");
    let compiled = match packages {
        Some(packages) => conlang_language::compile_with_packages_ref(&language, packages),
        None => compile_system(language),
    };
    compiled.map_err(|error| match error {
        conlang_language::CompileSystemError::Validation(report) => PreviewError::at(
            "編譯失敗",
            report
                .errors()
                .map(|diagnostic| format!("{}: {}", diagnostic.code, diagnostic.message))
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        other => PreviewError::at("編譯失敗", other),
    })
}

/// Run the complete derivation pipeline against a freshly compiled system.
pub fn preview_system(
    system: &conlang_language::CompiledSystem,
    request: &PreviewRequest,
) -> Result<PreviewResult, PreviewError> {
    conlang_observability::trace_entry!("app::preview", "preview_system");
    let fillers: Vec<_> = request
        .slots
        .iter()
        .map(|(slot, sign)| SlotFiller::sign(slot, sign))
        .collect();
    let derivation = system
        .derive_with_context(
            &request.sign,
            &fillers,
            &SlotMap::identity(),
            request.context.clone(),
        )
        .map_err(|e| PreviewError::at("推導失敗", e))?;
    let mut observations = BTreeMap::new();
    observations.insert("surface".into(), derivation.surface.clone());
    for (dimension, fields) in [
        ("phon", &derivation.token.phon),
        ("syn", &derivation.token.syn),
        ("prag", &derivation.token.prag),
    ] {
        for (name, value) in fields {
            observations.insert(
                format!(
                    "{dimension}.{}",
                    name.strip_prefix(&format!("{dimension}.")).unwrap_or(name)
                ),
                value.clone(),
            );
        }
    }
    observations.insert(
        "syn.categories".into(),
        derivation.token.syn_categories.join(", "),
    );
    semantic_fields("sem", &derivation.token.sem, &mut observations);
    for filler in &derivation.token.fillers {
        let prefix = format!("slot.{}", filler.slot);
        observations.insert(format!("{prefix}.sign"), filler.name.clone());
        observations.insert(format!("{prefix}.categories"), filler.categories.join(", "));
        for (dimension, fields) in [
            ("phon", &filler.phon),
            ("syn", &filler.syn),
            ("prag", &filler.prag),
        ] {
            for (name, value) in fields {
                observations.insert(
                    format!(
                        "{prefix}.{dimension}.{}",
                        name.strip_prefix(&format!("{dimension}.")).unwrap_or(name)
                    ),
                    value.clone(),
                );
            }
        }
        semantic_fields(&format!("{prefix}.sem"), &filler.sem, &mut observations);
    }
    Ok(PreviewResult {
        derivation,
        observations,
        compilation_diagnostics: system.validation.diagnostics().to_vec(),
    })
}

fn semantic_fields(prefix: &str, node: &SemNode, fields: &mut BTreeMap<String, String>) {
    fields.insert(
        format!("{prefix}.source"),
        match &node.source.package {
            Some(package) => format!("{package}:{}", node.source.sign),
            None => node.source.sign.clone(),
        },
    );
    fields.insert(format!("{prefix}.types"), node.types.join(", "));
    for (name, value) in &node.fields {
        fields.insert(format!("{prefix}.{name}"), value.clone());
    }
    for (name, value) in &node.features {
        fields.insert(format!("{prefix}.feature.{name}"), value.clone());
    }
    for sense in &node.senses {
        fields.insert(
            format!("{prefix}.sense.{}", sense.name),
            sense.gloss.clone(),
        );
    }
    for (index, edge) in node.edges.iter().enumerate() {
        fields.insert(
            format!("{prefix}.edge.{index}"),
            format!(
                "{} -> {} ({:?}, {:?})",
                edge.from, edge.to, edge.kind, edge.transparency
            ),
        );
    }
    for (role, child) in &node.roles {
        semantic_fields(&format!("{prefix}.role.{role}"), child, fields);
    }
}

impl PreviewError {
    // Keep stage and message unchanged while emitting the error at its catch point.
    fn at(stage: &'static str, error: impl std::fmt::Display) -> Self {
        let message = error.to_string();
        tracing::error!(target: "app::preview", stage, error = %message);
        Self { stage, message }
    }
}
