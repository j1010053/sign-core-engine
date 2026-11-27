//! Debug this module with `CONLANG_LOG=language::system=debug`; logs go to the host subscriber.
//! Public M1++ runtime path: Language -> validated compiled system -> stored
//! signs / constructions / derived tokens -> phon surface and complete trace.
//!
//! Private modules separate validation, Paradigm selection and phon execution.
//! This module retains the public types and Sign/application orchestration.

mod bundle;
mod cases;
mod paradigm;
mod phon;
mod validation;
mod values;

use paradigm::{paradigm_parameters, validate_paradigms};
pub use validation::{
    check_document, check_document_with_packages, check_language, check_language_with_libraries,
    check_language_with_packages,
};
pub(crate) use validation::{closed_list_hint, def_path_allowed, read_path_hint};
use validation::{
    validate_constructions_and_local_phon, validate_defs_and_rules, validate_duplicate_signs,
    validate_fp_expressions, validate_origin_graph, validate_source_language,
    validate_typed_schemas,
};

use crate::codegen::{self, Artifacts, CodegenError};
use crate::construction::{
    self, BoundFiller, CxgError, DerivedToken, FillerProvenance, OccurrenceRecord, SlotFiller,
    SlotMap, SlotMapOp,
};
use crate::diagnostic::{Diagnostic, DiagnosticSource, Severity, SourceLocation, ValidationReport};
use crate::library::{self, LibraryId, LibraryLoadError, LibrarySpec, ResolvedPackages};
use crate::ontology::OntologyRegistry;
use crate::sampling::{sample_weighted_index, WeightedSampleError};
use crate::semantic_dto::{SemanticDocumentError, SemanticDocumentV1, SemanticNodeV1};
use crate::synchronic::{self, RuleRecord, RuleStatus, SelfRead, SlotRead};
use crate::{
    CaseCondition, CaseSelection, Dim, Expression, Language, LanguageDocument, ParadigmId,
    SignApplication, SignArgumentValue, SignDef, SignId, SignItem, TypedCase,
};
use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;
use tshiatun_dsl::StepRecord;

#[derive(Debug, thiserror::Error)]
pub enum CompileSystemError {
    #[error(transparent)]
    Codegen(#[from] CodegenError),
    #[error(transparent)]
    Library(#[from] LibraryLoadError),
    #[error("M1++ validation failed")]
    Validation(ValidationReport),
}

#[derive(Debug, thiserror::Error)]
pub enum SystemError {
    #[error("unknown sign {0:?}")]
    UnknownSign(String),
    #[error(transparent)]
    Construction(#[from] CxgError),
    #[error("phon rule-set rejected: {0}")]
    PhonCompile(String),
    #[error("phon runtime: {0}")]
    PhonRuntime(String),
    #[error("derivation feature {dim:?}.{name} is undeclared")]
    UndeclaredDerivationFeature { dim: Dim, name: String },
    #[error("typed features are not supported in the {dim:?} dimension")]
    UnsupportedFeatureDimension { dim: Dim },
    #[error("derivation feature {dim:?}.{name} value {value:?} is outside enum({domain})")]
    DerivationFeatureOutOfDomain {
        dim: Dim,
        name: String,
        value: String,
        domain: String,
    },
    #[error(
        "derivation feature conflict at {dim:?}.{name}: expected {expected:?}, got {actual:?}"
    )]
    DerivationFeatureConflict {
        dim: Dim,
        name: String,
        expected: String,
        actual: String,
    },
    #[error("realization guard failed: {0}")]
    RealizationGuard(String),
    #[error("realized phon input is not pure: {0}")]
    ImpureRealizedPhon(String),
    #[error("unknown construction category {0:?}")]
    UnknownConstructionCategory(String),
    #[error("AMBIGUOUS_CONSTRUCTION: category {category:?} has candidates {candidates:?}")]
    AmbiguousConstruction {
        category: String,
        candidates: Vec<String>,
    },
    #[error("NO_MATCHING_CONSTRUCTION: category {category:?} has no compatible candidate")]
    NoMatchingConstruction { category: String },
    #[error("unknown candidate {0}")]
    UnknownCandidate(SignId),
    #[error("all candidate entrenchment weights are zero")]
    ZeroCandidateWeight,
    #[error("invalid Sign expression: {0}")]
    InvalidSignExpression(String),
    #[error("CASE_DEFAULT_MISSING: {context} has no matching branch and no base value")]
    CaseDefaultMissing { context: String },
    #[error("Sign application cycle: {0:?}")]
    SignApplicationCycle(Vec<String>),
}

/// Classify incompatibility for candidate enumeration only. A committed case
/// result propagates these errors just like every other evaluation failure.
fn is_hard_constraint_mismatch(error: &SystemError) -> bool {
    matches!(
        error,
        SystemError::UndeclaredDerivationFeature { .. }
            | SystemError::DerivationFeatureOutOfDomain { .. }
            | SystemError::DerivationFeatureConflict { .. }
            | SystemError::Construction(
                CxgError::CategoryMismatch { .. }
                    | CxgError::ResidualConstraintConflict { .. }
                    | CxgError::MissingRoles { .. }
                    | CxgError::RoleCategoryMismatch { .. }
                    | CxgError::SlotFeatureUndeclared { .. }
                    | CxgError::SlotFeatureSourceMissing { .. }
                    | CxgError::SlotFeatureOutOfDomain { .. }
                    | CxgError::SlotFeatureConflict { .. }
                    | CxgError::ConstraintDomainMismatch { .. }
                    | CxgError::ConstraintEqualityConflict { .. }
                    | CxgError::ConstraintOrderConflict { .. }
            )
    )
}

fn is_candidate_compatibility_mismatch(error: &SystemError) -> bool {
    is_hard_constraint_mismatch(error)
        || matches!(
            error,
            SystemError::Construction(CxgError::UnknownSlot { .. } | CxgError::Unsaturated(_))
        )
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DerivationContext {
    features: BTreeMap<(Dim, String), String>,
}

impl DerivationContext {
    pub fn new() -> DerivationContext {
        DerivationContext::default()
    }

    pub fn feature(
        mut self,
        dim: Dim,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> DerivationContext {
        self.features.insert((dim, name.into()), value.into());
        self
    }

    pub fn features(&self) -> &BTreeMap<(Dim, String), String> {
        &self.features
    }
}

/// 一個跑完 `evaluate_applied_sign`(token rules + sign-body `case:`)的 token。
///
/// 存在理由與 [`RealizedPhonInput`] 同一路數:用型別記錄「已經跨過哪一道關」。
/// `DerivedToken` 一種型別涵蓋了兩個差很多的狀態——`apply_construction` 之後的
/// 半成品,與完整求值後的成品——而 `realize_phon` 只對後者有意義。
///
/// 只由 [`CompiledSystem::evaluate_token`] 與內部的求值路徑產生。
#[derive(Debug, Clone)]
pub struct EvaluatedToken(DerivedToken);

impl EvaluatedToken {
    /// 只給已經走過 `evaluate_applied_sign` 的內部路徑用。crate 外無法構造,
    /// 這正是這個型別的用處。
    pub(crate) fn already_evaluated(token: DerivedToken) -> EvaluatedToken {
        EvaluatedToken(token)
    }

    pub fn as_token(&self) -> &DerivedToken {
        &self.0
    }

    /// **刻意不公開**:公開它等於開一條 `evaluate_token(x.into_token())` 的回頭路,
    /// 而重跑一次 token rules 不是冪等的。crate 外只需要 [`Self::as_token`] 讀。
    pub(crate) fn into_token(self) -> DerivedToken {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealizedPhonInput(String);

impl RealizedPhonInput {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhonRealization {
    pub input: RealizedPhonInput,
    /// Selected material before realization rules and global phonology.
    pub material: Option<crate::phon_parts::PhonMaterial>,
    /// `None` means the deep/default template was used.
    pub branch: Option<usize>,
    pub source: SourceLocation,
    pub slot_reads: Vec<SlotRead>,
    pub self_reads: Vec<SelfRead>,
    /// Typed phon cases, including recursively evaluated branches.
    pub cases: Vec<CaseRecord>,
    /// Rules executed by nested full-Sign applications used by phon projection.
    pub nested_rules: Vec<UnitRuleRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignEvaluation {
    pub sign: SignDef,
    pub records: Vec<RuleRecord>,
    /// Unevaluated local source used when a Sign-valued case adds a trait.
    /// Keeping it separate prevents inherited rules from being replayed over
    /// values already committed by an earlier Syn -> Sem -> Prag pass.
    source_sign: SignDef,
    context: DerivationContext,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum SignValue {
    Stored(SignEvaluation),
    Applied(DerivedToken),
}

impl SignValue {
    /// 取出可實現的 token。`Stored` 回 `None`——它是尚未套用的 Sign,沒有可實現的
    /// occurrence。
    ///
    /// 公開 API 交出的 `SignValue`(`evaluate_sign_expression`、`apply_arguments`)
    /// 一律已走過 `evaluate_applied_sign`,故 `Applied` 就是 [`EvaluatedToken`]。
    pub fn into_evaluated(self) -> Option<EvaluatedToken> {
        match self {
            SignValue::Applied(token) => Some(EvaluatedToken::already_evaluated(token)),
            SignValue::Stored(_) => None,
        }
    }

    /// Saturation is a state of a Sign value, never a separate entity type.
    pub fn is_saturated(&self) -> bool {
        self.residual_parameters()
            .iter()
            .all(|parameter| parameter.optional)
    }

    pub fn has_free_variables(&self) -> bool {
        !self.is_saturated()
    }

    pub fn residual_parameters(&self) -> Vec<crate::SignParameter> {
        match self {
            Self::Stored(evaluation) => construction::parameters_of(&evaluation.sign),
            Self::Applied(token) => token
                .residual_slots()
                .iter()
                .map(crate::SignParameter::from)
                .collect(),
        }
    }

    pub fn sign_id(&self) -> &SignId {
        match self {
            Self::Stored(evaluation) => &evaluation.sign.id,
            Self::Applied(token) => &token.construction_id,
        }
    }

    pub fn token(&self) -> Option<&DerivedToken> {
        match self {
            Self::Applied(token) => Some(token),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaseBranchStatus {
    Matched,
    Unmatched,
    /// Legacy trace compatibility; the case evaluator no longer emits this.
    MoreSpecificBlocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseRecord {
    pub selection: CaseSelection,
    pub branch: usize,
    pub status: CaseBranchStatus,
    pub source: SourceLocation,
    pub diagnostic_code: Option<&'static str>,
    /// Present when this ordinary first-match record was produced by a named
    /// horizontal Paradigm rather than a case owned by a Sign dimension.
    pub paradigm: Option<ParadigmCaseRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParadigmCaseRecord {
    pub paradigm_id: ParadigmId,
    pub paradigm: String,
    pub member_sign_id: SignId,
    pub member: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignExpressionEvaluation {
    pub value: SignValue,
    pub cases: Vec<CaseRecord>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConstructionCandidate {
    pub id: SignId,
    pub name: String,
    pub entrenchment: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandidateSet {
    pub category: String,
    pub candidates: Vec<ConstructionCandidate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandidateSelectionTrace {
    pub seed: Option<u64>,
    pub ordered: Vec<(SignId, f64)>,
    pub selected: SignId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateSelector {
    Deterministic,
    SampleEntrenchment { seed: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitRuleRecord {
    pub unit: String,
    pub record: RuleRecord,
}

#[derive(Debug, Clone)]
pub struct SystemDerivation {
    pub token: DerivedToken,
    pub surface: String,
    /// Filler records followed by construction/token records.
    pub rules: Vec<UnitRuleRecord>,
    pub phon_steps: Vec<StepRecord>,
    pub diagnostics: Vec<Diagnostic>,
    pub realization: PhonRealization,
    pub occurrences: Vec<OccurrenceRecord>,
    /// Typed feature/role/Sign cases in their committed evaluation order.
    pub cases: Vec<CaseRecord>,
}

impl SystemDerivation {
    /// Diagnostics can accompany a surface; callers must not treat that surface
    /// as successful when either the feature or phonology pipeline reports errors.
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
            || self.phon_steps.iter().any(|step| {
                step.diags
                    .iter()
                    .any(|d| d.level == tshiatun_core::diag::DiagLevel::Error)
            })
    }
}

#[derive(Debug, Clone)]
pub struct CompiledSystem {
    package_scope: crate::package_scope::PackageScope,
    instances: crate::specialization::InstanceIndex,
    /// Caller-owned source retained for compatibility and serialization.
    language: Language,
    /// Selected natural/plugin packages followed by caller source. Std traits
    /// remain ontology-only and are not copied into this view.
    effective_language: Language,
    libraries: Vec<LibraryId>,
    pub artifacts: Artifacts,
    pub ontology: OntologyRegistry,
    pub validation: ValidationReport,
}

/// **編譯語意版本**——同一份輸入在不同版本下可能編出不同的 `CompiledSystem`。
///
/// 用途:呼叫端的記憶體快取必須把它納入鍵,否則引擎升級後會沿用舊的編譯結果
/// (見 `conlang-app::compile::CompileKey`)。
///
/// # 什麼時候要 bump
///
/// **compile 的任何可觀測輸出改變時**——五個 pass 的產物、ontology 閉包語意、
/// projection 內容、診斷碼與嚴重度。純效能改動與註解不算。
///
/// # 誠實說明:沒有東西強制你 bump
///
/// 這是個約定,不是機制。唯一的旁證是 compile 的 **dump golden**(每 pass 一份)
/// ——編譯語意一變它們就會 churn,審查時看得到。若某次改動讓那些 golden 動了
/// 而此處沒動,那就是漏了。
pub const COMPILER_SEMANTICS_VERSION: &str = "conlang-compile/12";

/// Exact owned entry point requested by P38–P44. Use `compile_system_ref` when
/// the caller wants to retain its original `Language` without cloning first.
pub fn compile_system(language: Language) -> Result<CompiledSystem, CompileSystemError> {
    conlang_observability::trace_entry!("language::system", "compile_system");
    compile_with_libraries(language, LibrarySpec::default())
}

pub fn compile_system_ref(language: &Language) -> Result<CompiledSystem, CompileSystemError> {
    conlang_observability::trace_entry!("language::system", "compile_system_ref");
    compile_with_libraries_ref(language, &LibrarySpec::default())
}

pub fn compile_with_libraries(
    language: Language,
    spec: LibrarySpec,
) -> Result<CompiledSystem, CompileSystemError> {
    conlang_observability::trace_entry!("language::system", "compile_with_libraries");
    compile_with_libraries_ref(&language, &spec)
}

pub fn compile_with_libraries_ref(
    language: &Language,
    spec: &LibrarySpec,
) -> Result<CompiledSystem, CompileSystemError> {
    conlang_observability::trace_entry!("language::system", "compile_with_libraries_ref");
    let catalog = library::embedded_catalog()?;
    let packages = catalog.resolve_legacy(spec)?;
    compile_with_packages_ref(language, &packages)
}

/// Compile against an immutable resolver result.  Every downstream lookup,
/// diagnostic hint, and reported package ID comes from this same snapshot.
pub fn compile_with_packages_ref(
    language: &Language,
    packages: &ResolvedPackages,
) -> Result<CompiledSystem, CompileSystemError> {
    conlang_observability::trace_entry!("language::system", "compile_with_packages_ref");
    let (std, effective_source) = packages.compilation_sources(language).map_err(|message| {
        let mut report = ValidationReport::new();
        report.push(
            if message.starts_with("TYPE_")
                || message.starts_with("NESTED_")
                || message.starts_with("TEMPLATE_")
                || message.starts_with("SIGN_DUPLICATE:")
                || message.starts_with("ONTOLOGY_DUPLICATE_TRAIT:")
            {
                crate::specialization::diagnostic(message)
            } else {
                crate::Diagnostic::new(crate::Severity::Error, "PACKAGE_SYMBOL_RESOLUTION", message)
            },
        );
        CompileSystemError::Validation(report)
    })?;
    let prepared = crate::specialization::prepare(&std, &effective_source).map_err(|message| {
        let mut report = ValidationReport::new();
        report.push(crate::specialization::diagnostic(message));
        CompileSystemError::Validation(report)
    })?;
    if let Some((abstract_std, abstract_source)) = &prepared.abstract_validation {
        let report =
            validate_source_language(abstract_std, abstract_source, packages.available_exports());
        if report.has_errors() {
            return Err(CompileSystemError::Validation(report));
        }
    }
    let std = prepared.standard;
    let effective_source = prepared.language;
    // Validate source-level ontology/rules before the legacy compile pipeline
    // can collapse duplicate names into an unstructured CompileError.
    let pre_validation =
        validate_source_language(&std, &effective_source, packages.available_exports());
    if pre_validation.has_errors() {
        return Err(CompileSystemError::Validation(pre_validation));
    }

    // 展開要看得到 std 的 trait,否則顯式 `X[n]` 引用不到套件的東西
    let artifacts = codegen::compile_full_with(&effective_source, &[&std])?;
    let ordered = artifacts.pipeline.ordered.clone();
    let (registry, ontology_diags) = OntologyRegistry::build(&[&std, &ordered]);
    let registry = registry.with_available(packages.available_exports().clone());
    let mut validation = registry.validation_report(&[&std, &ordered], &ontology_diags);
    validation.extend(crate::ontology::belongs_reference_diagnostics(&[
        &std,
        &effective_source,
    ]));
    validate_duplicate_signs(&ordered, &mut validation);
    validate_defs_and_rules(&ordered, &[&std], &registry, &mut validation);
    validate_typed_schemas(&ordered, &[&std], &registry, &mut validation);
    validate_fp_expressions(&ordered, &registry, &mut validation);
    validate_origin_graph(&ordered, &mut validation);
    validate_constructions_and_local_phon(
        &ordered,
        &registry,
        Some(&artifacts.grammar.phon_source),
        &mut validation,
    );
    // Source-level validation can observe conflicts that the compile pipeline
    // legitimately resolves away.  Preserve those warnings in the public
    // report instead of returning a falsely empty post-resolution report.
    for diagnostic in pre_validation.diagnostics().iter().cloned() {
        if !validation.diagnostics().contains(&diagnostic) {
            validation.push(diagnostic);
        }
    }
    if validation.has_errors() {
        return Err(CompileSystemError::Validation(validation));
    }
    Ok(CompiledSystem {
        package_scope: packages.scope.clone(),
        instances: prepared.index,
        language: language.clone(),
        effective_language: ordered,
        libraries: packages.selection.packages.clone(),
        artifacts,
        ontology: registry,
        validation,
    })
}

/// Compile a stable caller document after running the same identity-aware
/// validation used by Primitive Edit and ChangeSet replay.
pub fn compile_document(
    document: &LanguageDocument,
    spec: &LibrarySpec,
) -> Result<CompiledSystem, CompileSystemError> {
    conlang_observability::trace_entry!("language::system", "compile_document");
    let catalog = library::embedded_catalog()?;
    let packages = catalog.resolve_legacy(spec)?;
    compile_document_with_packages(document, &packages)
}

pub fn compile_document_with_packages(
    document: &LanguageDocument,
    packages: &ResolvedPackages,
) -> Result<CompiledSystem, CompileSystemError> {
    conlang_observability::trace_entry!("language::system", "compile_document_with_packages");
    let report = check_document_with_packages(document, packages);
    if report.has_errors() {
        return Err(CompileSystemError::Validation(report));
    }
    compile_with_packages_ref(document.language(), packages)
}

impl CompiledSystem {
    fn external_callable(&self, name: &str) -> Result<String, SystemError> {
        self.package_scope
            .external_name(name, crate::LibraryExportKind::Sign, &self.language)
            .and_then(|name| {
                self.instances
                    .external(&name, crate::LibraryExportKind::Sign)
            })
            .map_err(SystemError::InvalidSignExpression)
    }

    fn external_application(
        &self,
        application: &SignApplication,
    ) -> Result<SignApplication, String> {
        let mut application = self
            .package_scope
            .external_application(application, &self.language)?;
        crate::package_scope::visit_application(&mut application, &mut |name, kind| {
            *name = self.instances.external(name, kind)?;
            Ok(())
        })?;
        Ok(application)
    }

    /// Stable source definition behind a specialized runtime Sign handle.
    pub fn source_sign_id<'a>(&'a self, instance: &'a SignId) -> &'a SignId {
        self.instances.origins.get(instance).unwrap_or(instance)
    }

    fn external_filler_names(
        &self,
        fillers: &[SlotFiller<'_>],
    ) -> Result<Vec<Option<String>>, SystemError> {
        fillers
            .iter()
            .map(|f| match f.filler {
                construction::Filler::Sign(name) => self.external_callable(name).map(Some),
                construction::Filler::Token(_) => Ok(None),
            })
            .collect()
    }

    fn bind_external_fillers<'a>(
        fillers: &[SlotFiller<'a>],
        names: &'a [Option<String>],
    ) -> Vec<SlotFiller<'a>> {
        fillers
            .iter()
            .zip(names)
            .map(|(f, name)| SlotFiller {
                slot: f.slot,
                filler: name
                    .as_deref()
                    .map(construction::Filler::Sign)
                    .unwrap_or(f.filler),
            })
            .collect()
    }

    fn external_mapping(&self, mapping: &SlotMap) -> Result<SlotMap, SystemError> {
        let mut ops = mapping.ops().to_vec();
        for op in &mut ops {
            match op {
                SlotMapOp::AutoFill { filler, .. } => *filler = self.external_callable(filler)?,
                SlotMapOp::AutoFillCall { filler, .. } => {
                    *filler = self
                        .external_application(filler)
                        .map_err(SystemError::InvalidSignExpression)?
                }
                _ => {}
            }
        }
        Ok(SlotMap::from_ops(ops))
    }

    pub fn language(&self) -> &Language {
        &self.language
    }

    pub fn effective_language(&self) -> &Language {
        &self.effective_language
    }

    /// A callable public spelling for a compiled symbol, or `None` for a
    /// package-private declaration. Caller-owned declarations remain visible.
    /// Query catalogs use this instead of offering internal compilation keys.
    pub fn public_symbol_name(&self, key: &str, kind: crate::LibraryExportKind) -> Option<String> {
        let spelling = self.instances.spelling(key, kind)?;
        self.package_scope.public_spelling(&spelling, kind)
    }

    /// Match compiled category identities against a caller-visible trait name.
    /// Invalid, private or ambiguous external names do not match a query.
    pub fn categories_satisfy(&self, categories: &[String], required: &str) -> bool {
        self.package_scope
            .external_name(required, crate::LibraryExportKind::Trait, &self.language)
            .and_then(|name| {
                self.instances
                    .external(&name, crate::LibraryExportKind::Trait)
            })
            .is_ok_and(|name| self.ontology.categories_satisfy(categories, &name))
    }

    /// Public callable interface shared by direct Sign and Paradigm
    /// applications. A Paradigm exposes the residual parameter list common to
    /// every possible member, so callers can validate/author arguments before
    /// the selector has observed a runtime feature bundle.
    pub fn callable_parameters(&self, name: &str) -> Option<Vec<crate::SignParameter>> {
        let name = self.external_callable(name).ok()?;
        let name = name.as_str();
        if let Some(sign) = self.effective_language.sign_named(name) {
            let effective = self.ontology.effective_sign(sign);
            return Some(construction::parameters_of(&effective));
        }
        paradigm_parameters(&self.effective_language, &self.ontology, name)
    }

    pub fn libraries(&self) -> &[LibraryId] {
        &self.libraries
    }

    pub fn validate_semantic_document(
        &self,
        document: &SemanticDocumentV1,
    ) -> Result<crate::sem::SemNode, SemanticDocumentError> {
        conlang_observability::trace_entry!("language::system", "validate_semantic_document");
        if document.schema != crate::SEMANTIC_SCHEMA_V1 {
            return Err(SemanticDocumentError::UnknownSchema(
                document.schema.clone(),
            ));
        }
        fn validate_node(
            system: &CompiledSystem,
            node: &SemanticNodeV1,
        ) -> Result<(), SemanticDocumentError> {
            if node.source.sign.trim().is_empty() {
                return Err(SemanticDocumentError::Invalid(
                    "semantic source sign cannot be empty".to_owned(),
                ));
            }
            if let Some(package) = &node.source.package {
                let id = LibraryId::from_str(package).map_err(|_| {
                    SemanticDocumentError::Invalid(format!(
                        "invalid semantic source package {package:?}"
                    ))
                })?;
                if !system.libraries.iter().any(|loaded| loaded == &id) {
                    return Err(SemanticDocumentError::Invalid(format!(
                        "semantic source package {package:?} is not loaded"
                    )));
                }
            }
            for category in &node.types {
                if !system.ontology.has(category) {
                    return Err(SemanticDocumentError::Invalid(format!(
                        "unknown semantic trait {category:?}"
                    )));
                }
                // P71-S:此處曾要求每個型別都在 `Semantic` 之下。`Semantic` 只是
                // `std:core` 的一個 trait,引擎不得據以設限;且 R14 之後 `types`
                // 是**完整閉包**,合法 sign 的閉包本就含非 Semantic 範疇
                // (如 `AgreementBearer`),該檢查會讓正常的 round-trip 失敗。
                // 上面的 `has(category)` 已足以擋掉不存在的範疇。
            }
            let schema_sign = if let Some(id) = &node.construction_id {
                system
                    .effective_language
                    .signs
                    .iter()
                    .find(|sign| &sign.id == id)
                    .cloned()
                    .ok_or_else(|| {
                        SemanticDocumentError::Invalid(format!(
                            "unknown semantic construction identity {:?}",
                            id
                        ))
                    })?
            } else {
                SignDef {
                    exported: false,
                    id: crate::SignId::synthetic(),
                    name: "#semantic-document-schema".to_owned(),
                    body: (node
                        .types
                        .iter()
                        .cloned()
                        .map(|name| SignItem::TraitMount {
                            name,
                            kind: crate::TraitMountKind::Declaration,
                            args: vec![],
                        })
                        .collect::<Vec<_>>())
                    .into(),
                }
            };
            let effective = system.ontology.effective_sign(&schema_sign);
            let features = effective
                .items
                .iter()
                .filter_map(|item| match item {
                    SignItem::FeatureDecl(feature) if feature.dim == Dim::Sem => {
                        Some((feature.name.as_str(), feature))
                    }
                    _ => None,
                })
                .collect::<BTreeMap<_, _>>();
            for (name, value) in &node.features {
                let Some(declaration) = features.get(name.as_str()) else {
                    return Err(SemanticDocumentError::Invalid(format!(
                        "undeclared semantic feature {name:?}"
                    )));
                };
                if !declaration.values.contains(value) {
                    return Err(SemanticDocumentError::Invalid(format!(
                        "semantic feature {name:?} value {value:?} is outside enum({})",
                        declaration.values.join(", ")
                    )));
                }
            }
            let roles = effective
                .items
                .iter()
                .filter_map(|item| match item {
                    SignItem::RoleDecl(role) => Some((role.name.as_str(), role)),
                    _ => None,
                })
                .collect::<BTreeMap<_, _>>();
            for name in node.roles.keys() {
                if !roles.contains_key(name.as_str()) {
                    return Err(SemanticDocumentError::Invalid(format!(
                        "unknown semantic role {name:?}"
                    )));
                }
            }
            for role in roles.values().filter(|role| !role.optional) {
                if !node.roles.contains_key(&role.name) {
                    return Err(SemanticDocumentError::Invalid(format!(
                        "missing required semantic role {:?}",
                        role.name
                    )));
                }
            }
            for (name, child) in &node.roles {
                let declaration = roles[name.as_str()];
                if !declaration.constraint.is_satisfied_by_instance(
                    &child.types,
                    child.construction_id.as_ref(),
                    &system.ontology,
                ) {
                    return Err(SemanticDocumentError::Invalid(format!(
                        "role {name:?} requires [{}]",
                        declaration.constraint.display_name()
                    )));
                }
                validate_node(system, child)?;
            }
            Ok(())
        }
        validate_node(self, &document.root)?;
        Ok(document.root.clone().into_sem_node())
    }

    pub fn evaluate_sign(&self, name: &str) -> Result<SignEvaluation, SystemError> {
        conlang_observability::trace_entry!("language::system", "evaluate_sign");
        let name = self.external_callable(name)?;
        self.evaluate_sign_with_context_internal(&name, &DerivationContext::new())
            .map(|(evaluation, _)| evaluation)
    }

    fn evaluate_sign_with_context_internal(
        &self,
        name: &str,
        context: &DerivationContext,
    ) -> Result<(SignEvaluation, Vec<CaseRecord>), SystemError> {
        let local = self
            .effective_language
            .sign_named(name)
            .ok_or_else(|| SystemError::UnknownSign(name.to_owned()))?;
        self.evaluate_source_sign_with_context(local, context)
    }

    fn evaluate_source_sign_with_context(
        &self,
        local: &SignDef,
        context: &DerivationContext,
    ) -> Result<(SignEvaluation, Vec<CaseRecord>), SystemError> {
        let mut sign = self.ontology.effective_sign(local);
        for ((dim, feature), value) in context.features() {
            if !matches!(dim, Dim::Syn | Dim::Sem | Dim::Prag) {
                return Err(SystemError::UnsupportedFeatureDimension { dim: *dim });
            }
            let declaration = sign.items.iter().rev().find_map(|item| match item {
                SignItem::FeatureDecl(declaration)
                    if declaration.dim == *dim && declaration.name == *feature =>
                {
                    Some(declaration)
                }
                _ => None,
            });
            let Some(declaration) = declaration else {
                return Err(SystemError::UndeclaredDerivationFeature {
                    dim: *dim,
                    name: feature.clone(),
                });
            };
            if !declaration.values.contains(value) {
                return Err(SystemError::DerivationFeatureOutOfDomain {
                    dim: *dim,
                    name: feature.clone(),
                    value: value.clone(),
                    domain: declaration.values.join(", "),
                });
            }
            let path = format!("{}.{}", dim.keyword(), feature);
            if let Some(actual) = sign
                .project(*dim, &self.ontology)
                .defs
                .iter()
                .find(|(candidate, _)| candidate == &path)
                .map(|(_, actual)| actual)
            {
                if actual != value {
                    return Err(SystemError::DerivationFeatureConflict {
                        dim: *dim,
                        name: feature.clone(),
                        expected: value.clone(),
                        actual: actual.clone(),
                    });
                }
            } else {
                sign = synchronic::Patch::for_dim(*dim)
                    .set(feature, value)
                    .apply(&sign);
            }
        }
        let mut records = Vec::new();
        let mut cases = Vec::new();
        for dim in [Dim::Syn, Dim::Sem, Dim::Prag] {
            let (next, pass) = synchronic::run_sign_dim_rules(&sign, dim, &self.ontology);
            sign = next;
            records.extend(pass);
            sign = self.apply_sign_feature_expressions(sign, dim, &mut cases)?;
        }
        Self::check_sign_context(&sign, context, &self.ontology)?;
        Ok((
            SignEvaluation {
                sign,
                records,
                source_sign: local.clone(),
                context: context.clone(),
            },
            cases,
        ))
    }

    pub fn evaluate_sign_with_context(
        &self,
        name: &str,
        context: &DerivationContext,
    ) -> Result<SignEvaluation, SystemError> {
        conlang_observability::trace_entry!("language::system", "evaluate_sign_with_context");
        let name = self.external_callable(name)?;
        self.evaluate_sign_with_context_internal(&name, context)
            .map(|(evaluation, _)| evaluation)
    }

    fn case_condition_matches(
        &self,
        value: &SignValue,
        case: &TypedCase,
        condition: &CaseCondition,
    ) -> Result<crate::case_eval::CaseMatch, SystemError> {
        match value {
            SignValue::Stored(evaluation) => {
                synchronic::sign_case_matches(&evaluation.sign, case, condition, &self.ontology)
            }
            SignValue::Applied(token) => {
                synchronic::token_case_matches(token, case, condition, &self.ontology)
            }
        }
        .map_err(SystemError::InvalidSignExpression)
    }

    fn apply_sign_feature_expressions(
        &self,
        sign: SignDef,
        dim: Dim,
        records: &mut Vec<CaseRecord>,
    ) -> Result<SignDef, SystemError> {
        synchronic::run_sign_feature_expressions(&sign, dim, &self.ontology, |_, event| {
            records.push(event.into());
        })
        .map_err(SystemError::from)
    }

    fn contextual_base_sign(&self, evaluation: &SignEvaluation) -> Result<SignDef, SystemError> {
        let mut base = self.ontology.effective_sign(&evaluation.source_sign);
        for ((dim, name), value) in evaluation.context.features() {
            if !matches!(dim, Dim::Syn | Dim::Sem | Dim::Prag) {
                return Err(SystemError::UnsupportedFeatureDimension { dim: *dim });
            }
            let declaration = base.items.iter().rev().find_map(|item| match item {
                SignItem::FeatureDecl(feature) if feature.dim == *dim && feature.name == *name => {
                    Some(feature)
                }
                _ => None,
            });
            let Some(declaration) = declaration else {
                return Err(SystemError::UndeclaredDerivationFeature {
                    dim: *dim,
                    name: name.clone(),
                });
            };
            if !declaration.values.contains(value) {
                return Err(SystemError::DerivationFeatureOutOfDomain {
                    dim: *dim,
                    name: name.clone(),
                    value: value.clone(),
                    domain: declaration.values.join(", "),
                });
            }
            let path = format!("{}.{}", dim.keyword(), name);
            let actual = base
                .project(*dim, &self.ontology)
                .defs
                .iter()
                .find(|(candidate, _)| candidate == &path)
                .map(|(_, actual)| actual.clone());
            match actual.as_deref() {
                Some(actual) if actual != value => {
                    return Err(SystemError::DerivationFeatureConflict {
                        dim: *dim,
                        name: name.clone(),
                        expected: value.clone(),
                        actual: actual.to_owned(),
                    })
                }
                Some(_) => {}
                None => {
                    base = synchronic::Patch::for_dim(*dim)
                        .set(name, value)
                        .apply(&base);
                }
            }
        }
        Ok(base)
    }

    fn bound_filler_from_value(&self, value: &SignValue) -> Result<BoundFiller, SystemError> {
        match value {
            SignValue::Stored(evaluation) => Ok(BoundFiller::Owned {
                committed: evaluation.sign.clone(),
                base: self.contextual_base_sign(evaluation)?,
                provenance: FillerProvenance::StoredSign(evaluation.source_sign.name.clone()),
            }),
            SignValue::Applied(token) => Ok(BoundFiller::Derived(Box::new(token.clone()))),
        }
    }

    fn apply_sign_application(
        &self,
        current: &SignValue,
        application: &SignApplication,
        stack: &[String],
        rules: &mut Vec<UnitRuleRecord>,
        cases: &mut Vec<CaseRecord>,
    ) -> Result<SignValue, SystemError> {
        let Some(callee) = application.callee.named() else {
            return self.apply_value_application(current, application, stack, rules, cases);
        };
        if stack.iter().any(|name| name == callee) {
            let mut cycle = stack.to_vec();
            cycle.push(callee.to_owned());
            return Err(SystemError::SignApplicationCycle(cycle));
        }
        if let Some(paradigm) = self.effective_language.paradigm_named(callee).cloned() {
            return self.apply_paradigm_application(
                current,
                &paradigm,
                application,
                stack,
                rules,
                cases,
            );
        }
        let local = self
            .effective_language
            .sign_named(callee)
            .ok_or_else(|| SystemError::UnknownSign(callee.to_owned()))?;
        let effective = self.ontology.effective_sign(local);
        let parameters = construction::parameters_of(&effective);
        let mut bindings = Vec::<(String, Option<BoundFiller>)>::new();
        let mut application_mapping = SlotMap::identity();
        let mut next_stack = stack.to_vec();
        next_stack.push(callee.to_owned());
        for argument in &application.arguments {
            let name = match &argument.name {
                Some(name) => name.clone(),
                None if parameters.len() == 1 => parameters[0].name.clone(),
                None => {
                    return Err(SystemError::InvalidSignExpression(format!(
                        "positional shorthand for {:?} requires exactly one slot",
                        application.callee
                    )))
                }
            };
            if !parameters.iter().any(|parameter| parameter.name == name) {
                return Err(SystemError::InvalidSignExpression(format!(
                    "unknown argument {name:?} for {:?}",
                    application.callee
                )));
            }
            if bindings.iter().any(|(bound, _)| bound == &name) {
                return Err(SystemError::InvalidSignExpression(format!(
                    "argument {name:?} is supplied more than once"
                )));
            }
            let value =
                match self.argument_value(current, &argument.value, &next_stack, rules, cases)? {
                    Some(value) => Some(self.bound_filler_from_value(&value)?),
                    None => {
                        let SignArgumentValue::Slot(slot) = &argument.value else {
                            unreachable!()
                        };
                        if slot != &name {
                            application_mapping = application_mapping.with_argument_alias(&name, slot);
                        }
                        None
                    }
                };
            bindings.push((name, value));
        }

        // A nullary Sign application is identity-preserving: it evaluates the
        // stored Sign and returns that same SignId. It is a real callable even
        // though the legacy construction layer correctly says it has no
        // slots. This is the V3 meaning of `be()`.
        if parameters.is_empty() {
            let (evaluation, local_cases) =
                self.evaluate_source_sign_with_context(local, &DerivationContext::new())?;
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
            let mut value = SignValue::Stored(evaluation);
            for expression in expressions {
                let Expression::Case(case) = expression else {
                    return Err(SystemError::InvalidSignExpression(
                        "Sign body expression must return Sign".to_owned(),
                    ));
                };
                value = self.evaluate_sign_case(value, &case, cases, &next_stack, rules)?;
            }
            return Ok(value);
        }

        let committed = bindings
            .into_iter()
            .filter_map(|(name, value)| value.map(|value| (name, value)))
            .collect::<Vec<_>>();
        let mut token = construction::resume_with(
            &self.effective_language,
            &self.ontology,
            callee,
            &committed,
            &[],
            &application_mapping,
        )?;
        if let SignValue::Applied(source) = current {
            let mut inherited_context = DerivationContext::new();
            for ((dim, name), value) in source.context_features() {
                inherited_context = inherited_context.feature(*dim, name.clone(), value.clone());
            }
            token = self.apply_context(token, &inherited_context)?;
        }
        self.evaluate_applied_sign(token, &next_stack, rules, cases)
    }

    fn resolve_deferred_autofills(
        &self,
        token: DerivedToken,
        stack: &[String],
        rules: &mut Vec<UnitRuleRecord>,
        cases: &mut Vec<CaseRecord>,
    ) -> Result<DerivedToken, SystemError> {
        let effective = self.ontology.effective_sign(token.source_sign());
        let bound = token
            .bound_fillers()
            .iter()
            .map(|(slot, _)| slot.as_str())
            .collect::<BTreeSet<_>>();
        let pending = construction::slot_map_of(&effective)
            .ops()
            .iter()
            .filter_map(|operation| match operation {
                SlotMapOp::AutoFillCall { slot, filler } if !bound.contains(slot.as_str()) => {
                    Some((slot.clone(), filler.clone()))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        if pending.is_empty() {
            return Ok(token);
        }

        // Compute the consumer's Syn -> Sem -> Prag rules once as a probe
        // before selecting any filler. The probe trace is intentionally not
        // committed: after all fillers are chosen we rebuild and run the
        // ordinary pipeline once. This lets rules such as
        // `person => $slot.subject.syn.person` feed a Paradigm without letting
        // an earlier autofill leak into selection of a later one.
        let (probe_token, _, _) = self.run_token_rules(token.clone())?;
        let probe = SignValue::Applied(probe_token);
        let mut additions = Vec::with_capacity(pending.len());
        for (slot, application) in pending {
            let value = self.apply_sign_application(&probe, &application, stack, rules, cases)?;
            if value.has_free_variables() {
                return Err(SystemError::InvalidSignExpression(format!(
                    "autofill {slot:?} selected an unsaturated Sign with residual parameters {:?}",
                    value.residual_parameters()
                )));
            }
            additions.push((slot, self.bound_filler_from_value(&value)?));
        }

        let mut committed = token.bound_fillers().to_vec();
        committed.extend(additions);
        let mut rebuilt = construction::resume_with(
            &self.effective_language,
            &self.ontology,
            &token.construction,
            &committed,
            &[],
            token.invocation_mapping(),
        )?;
        let mut context = DerivationContext::new();
        for ((dim, name), value) in token.context_features() {
            context = context.feature(*dim, name.clone(), value.clone());
        }
        rebuilt = self.apply_context(rebuilt, &context)?;
        Ok(rebuilt)
    }

    fn evaluate_applied_sign(
        &self,
        token: DerivedToken,
        stack: &[String],
        rules: &mut Vec<UnitRuleRecord>,
        cases: &mut Vec<CaseRecord>,
    ) -> Result<SignValue, SystemError> {
        let token = self.resolve_deferred_autofills(token, stack, rules, cases)?;
        let selection_base =
            crate::phon_parts::needs_material(&token.rule_sign).then(|| Box::new(token.clone()));
        let token = self.finalize_part_occurrences(token, stack, rules, cases, false)?;
        let expressions = token
            .rule_sign
            .items
            .iter()
            .filter_map(|item| match item {
                SignItem::SignExpression(expression) => Some(expression.expression.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();
        let (token, token_rules, token_cases) = self.run_token_rules(token)?;
        rules.extend(token_rules);
        cases.extend(token_cases);
        let mut value = SignValue::Applied(token);
        for (index, expression) in expressions.iter().enumerate() {
            let Expression::Case(case) = expression else {
                return Err(SystemError::InvalidSignExpression(
                    "Sign body expression must return Sign".to_owned(),
                ));
            };
            value = self.evaluate_sign_case(value, &case, cases, stack, rules)?;
            if index + 1 < expressions.len() {
                if let SignValue::Applied(token) = value {
                    let pending = crate::phon_parts::schedule::pending_slots(&token);
                    if pending.is_empty() {
                        value = SignValue::Applied(token);
                        continue;
                    }
                    let deferred = crate::phon_parts::conditional_expression_targets(
                        expressions[index + 1..].iter(),
                    );
                    let token = self.finalize_part_occurrences_waiting(
                        token, stack, rules, cases, false, &deferred,
                    )?;
                    let token = if crate::phon_parts::schedule::pending_slots(&token) != pending {
                        let (token, committed, selected) = self.run_token_rules(token)?;
                        rules.extend(committed);
                        cases.extend(selected);
                        token
                    } else {
                        token
                    };
                    value = SignValue::Applied(token);
                }
            }
        }
        if let SignValue::Applied(token) = value {
            let mut token = self.finalize_part_occurrences(token, stack, rules, cases, true)?;
            if let Some(base) = selection_base {
                if base.construction_id == token.construction_id {
                    token.selection_base = Some(base);
                }
            }
            value = SignValue::Applied(token);
        }
        Ok(value)
    }

    /// Resolve each occurrence once after its consumer's selected fragment has
    /// supplied slot features. Material reads themselves never run Sign code.
    fn finalize_part_occurrences(
        &self,
        token: DerivedToken,
        stack: &[String],
        rules: &mut Vec<UnitRuleRecord>,
        cases: &mut Vec<CaseRecord>,
        finish: bool,
    ) -> Result<DerivedToken, SystemError> {
        let deferred = if finish {
            std::collections::BTreeSet::new()
        } else {
            crate::phon_parts::conditional_slot_targets(&token.rule_sign)
        };
        self.finalize_part_occurrences_waiting(token, stack, rules, cases, finish, &deferred)
    }

    fn finalize_part_occurrences_waiting(
        &self,
        mut token: DerivedToken,
        stack: &[String],
        rules: &mut Vec<UnitRuleRecord>,
        cases: &mut Vec<CaseRecord>,
        finish: bool,
        deferred: &std::collections::BTreeSet<String>,
    ) -> Result<DerivedToken, SystemError> {
        use construction::BoundFiller;
        let mut bound = token.bound_fillers().to_vec();
        let mut changed = false;
        for (slot, filler) in &mut bound {
            if deferred.contains(slot) {
                continue;
            }
            let pending = match filler {
                BoundFiller::Owned { committed, .. } => crate::phon_parts::has_parts(committed),
                BoundFiller::Derived(child) => {
                    child.resolved_form.is_none()
                        && crate::phon_parts::needs_material(&child.rule_sign)
                }
            };
            if !pending {
                if let BoundFiller::Derived(child) = filler {
                    if child.resolved_form.is_some()
                        && !crate::phon_parts::has_parts(&child.rule_sign)
                        && child.realized_phon_input().is_none()
                        && child.is_saturated()
                    {
                        let realized = self
                            .realize_phon(&EvaluatedToken::already_evaluated((**child).clone()))?;
                        child.record_realized_phon_input(realized.input.into_inner());
                        child.realized_material = realized.material;
                        cases.extend(realized.cases);
                        rules.extend(realized.nested_rules);
                        changed = true;
                    }
                }
                continue;
            }
            let child = match filler {
                BoundFiller::Owned {
                    committed, base, ..
                } => {
                    let mut runtime = self.effective_language.clone();
                    if let Some(source) =
                        runtime.signs.iter_mut().find(|sign| sign.name == base.name)
                    {
                        *source = base.clone();
                    } else {
                        runtime.signs.push(base.clone());
                    }
                    let mut child = construction::instantiate_sign(
                        &runtime,
                        &self.ontology,
                        &base.name,
                        &[],
                        &SlotMap::identity(),
                    )?;
                    let base_syn = base.project(Dim::Syn, &self.ontology);
                    let mut context = DerivationContext::new();
                    for (path, value) in committed.project(Dim::Syn, &self.ontology).defs {
                        if base_syn
                            .defs
                            .iter()
                            .any(|(key, held)| key == &path && held == &value)
                        {
                            continue;
                        }
                        if let Some(name) = path.strip_prefix("syn.") {
                            context = context.feature(Dim::Syn, name, value);
                        }
                    }
                    child = self.apply_context(child, &context)?;
                    child
                }
                BoundFiller::Derived(child) => (**child).clone(),
            };
            let mut child_stack = stack.to_vec();
            child_stack.push(child.construction.clone());
            let mut child_rules = Vec::new();
            let value = self.evaluate_applied_sign(child, &child_stack, &mut child_rules, cases)?;
            let mut child = self.evaluated_value_token(value)?.into_token();
            if !crate::phon_parts::has_parts(&child.rule_sign) && child.is_saturated() {
                let realized =
                    self.realize_phon(&EvaluatedToken::already_evaluated(child.clone()))?;
                child.record_realized_phon_input(realized.input.into_inner());
                child.realized_material = realized.material;
                cases.extend(realized.cases);
                child_rules.extend(realized.nested_rules);
            }
            rules.extend(child_rules.into_iter().map(|mut record| {
                record.unit = format!("{slot}.{}", record.unit);
                record
            }));
            *filler = BoundFiller::Derived(Box::new(child));
            changed = true;
        }
        if changed {
            let mut runtime = self.effective_language.clone();
            if let Some(source) = runtime
                .signs
                .iter_mut()
                .find(|sign| sign.name == token.construction)
            {
                *source = token.source_sign().clone();
            } else {
                runtime.signs.push(token.source_sign().clone());
            }
            let mut rebuilt = construction::resume_sign(
                &runtime,
                &self.ontology,
                &token.construction,
                &bound,
                &[],
                token.invocation_mapping(),
            )?;
            let mut context = DerivationContext::new();
            for ((dim, name), value) in token.context_features() {
                context = context.feature(*dim, name.clone(), value.clone());
            }
            rebuilt = self.apply_context(rebuilt, &context)?;
            // The consumer's cases are already committed. Rebind its semantic
            // roles against the completed children without selecting cases again.
            token = if finish {
                self.run_token_rules(rebuilt)?.0
            } else {
                rebuilt
            };
        }
        let uses_parts = crate::phon_parts::needs_material(&token.rule_sign)
            || token.bound_fillers().iter().any(|(_, filler)| matches!(filler, BoundFiller::Derived(child) if child.resolved_form.is_some()));
        if finish && token.is_saturated() && uses_parts {
            token.resolved_form =
                Some(crate::phon_parts::resolve(&token).map_err(construction::CxgError::from)?);
            if crate::phon_parts::has_parts(&token.rule_sign) {
                crate::phon_parts::validate_positions(
                    &token,
                    token
                        .phon_material()
                        .unwrap_or(&crate::phon_parts::PhonMaterial::default()),
                )
                .map_err(construction::CxgError::from)?;
            }
            if let Some(material) = token.phon_material() {
                // Realization may select another template. Position constraints
                // are checked against that selected material in realize_phon.
                let root = format!("/{}/", material.text);
                if let Some((_, value)) = token.phon.iter_mut().find(|(path, _)| path == "phon") {
                    *value = root;
                }
            }
        }
        Ok(token)
    }

    fn rebuild_applied_with_source(
        &self,
        source: &DerivedToken,
        source_sign: SignDef,
        _stack: &[String],
        rules: &mut Vec<UnitRuleRecord>,
        cases: &mut Vec<CaseRecord>,
    ) -> Result<SignValue, SystemError> {
        let mut runtime = self.effective_language.clone();
        if let Some(existing) = runtime
            .signs
            .iter_mut()
            .find(|candidate| candidate.name == source_sign.name)
        {
            *existing = source_sign.clone();
        } else {
            runtime.signs.push(source_sign.clone());
        }
        let mut token = construction::resume_sign(
            &runtime,
            &self.ontology,
            &source_sign.name,
            source.bound_fillers(),
            &[],
            source.invocation_mapping(),
        )?;
        let mut context = DerivationContext::new();
        for ((dim, name), value) in source.context_features() {
            context = context.feature(*dim, name.clone(), value.clone());
        }
        token = self.apply_context(token, &context)?;
        // Rebuild from the deep/base token and run its dimension rules, but do
        // not replay Sign-level cases already traversed by the caller.  A
        // fragment may add nested cases; `apply_sign_fragment` evaluates only
        // those newly introduced expressions after this rebuild.
        let (token, token_rules, token_cases) = self.run_token_rules(token)?;
        rules.extend(token_rules);
        cases.extend(token_cases);
        let value = SignValue::Applied(token);
        if let SignValue::Applied(token) = &value {
            Self::check_context(token, &context)?;
        }
        Ok(value)
    }

    fn apply_sign_fragment(
        &self,
        current: SignValue,
        items: &[SignItem],
        records: &mut Vec<CaseRecord>,
        stack: &[String],
        rules: &mut Vec<UnitRuleRecord>,
    ) -> Result<SignValue, SystemError> {
        if items.iter().any(|item| {
            matches!(
                item,
                SignItem::TraitMount {
                    kind: crate::TraitMountKind::Whole | crate::TraitMountKind::Block(_),
                    ..
                }
            )
        }) {
            return Err(SystemError::InvalidSignExpression(
                "unexpanded trait use reached a SignContext fragment".to_owned(),
            ));
        }

        let nested = items
            .iter()
            .filter_map(|item| match item {
                SignItem::SignExpression(expression) => Some(expression.expression.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();

        let mut rebuilt = match current {
            SignValue::Stored(evaluation) => {
                let mut source = evaluation.source_sign.clone();
                source.items.extend(items.iter().cloned());
                let (evaluation, fragment_cases) =
                    self.evaluate_source_sign_with_context(&source, &evaluation.context)?;
                records.extend(fragment_cases);
                SignValue::Stored(evaluation)
            }
            SignValue::Applied(token) => {
                let mut source = token.source_sign().clone();
                source.items.extend(items.iter().cloned());
                self.rebuild_applied_with_source(&token, source, stack, rules, records)?
            }
        };

        for expression in nested {
            let Expression::Case(case) = expression else {
                return Err(SystemError::InvalidSignExpression(
                    "SignContext fragment contains a non-case Sign expression".to_owned(),
                ));
            };
            rebuilt = self.evaluate_sign_case(rebuilt, &case, records, stack, rules)?;
        }
        Ok(rebuilt)
    }

    fn apply_case_memberships(
        &self,
        result: SignValue,
        memberships: &[String],
        records: &mut Vec<CaseRecord>,
        stack: &[String],
        rules: &mut Vec<UnitRuleRecord>,
    ) -> Result<SignValue, SystemError> {
        if memberships.is_empty() {
            return Ok(result);
        }
        for category in memberships {
            if !self.ontology.has(category) {
                return Err(SystemError::InvalidSignExpression(format!(
                    "unknown branch membership {category:?}"
                )));
            }
        }
        match result {
            SignValue::Stored(evaluation) => {
                let mut source = evaluation.source_sign.clone();
                for category in memberships {
                    if !source
                        .items
                        .iter()
                        .any(|item| matches!(item, SignItem::TraitMount { name: value, kind: crate::TraitMountKind::Declaration, .. } if value == category))
                    {
                        source.items.push(SignItem::TraitMount { name: category.clone(), kind: crate::TraitMountKind::Declaration, args: vec![] });
                    }
                }
                let (evaluation, membership_cases) =
                    self.evaluate_source_sign_with_context(&source, &evaluation.context)?;
                records.extend(membership_cases);
                Ok(SignValue::Stored(evaluation))
            }
            SignValue::Applied(token) => {
                let mut source = token.source_sign().clone();
                for category in memberships {
                    if !source
                        .items
                        .iter()
                        .any(|item| matches!(item, SignItem::TraitMount { name: value, kind: crate::TraitMountKind::Declaration, .. } if value == category))
                    {
                        source.items.push(SignItem::TraitMount { name: category.clone(), kind: crate::TraitMountKind::Declaration, args: vec![] });
                    }
                }
                self.rebuild_applied_with_source(&token, source, stack, rules, records)
            }
        }
    }

    /// Evaluate a V2 Sign as a total FP expression.  V1 signs simply return
    /// their ordinary evaluated four-dimensional value.
    pub fn evaluate_sign_expression(
        &self,
        name: &str,
        context: &DerivationContext,
    ) -> Result<SignExpressionEvaluation, SystemError> {
        conlang_observability::trace_entry!("language::system", "evaluate_sign_expression");
        let resolved = self.external_callable(name)?;
        let name = resolved.as_str();
        let (evaluated, mut cases) = self.evaluate_sign_with_context_internal(name, context)?;
        let expressions = evaluated
            .sign
            .items
            .iter()
            .filter_map(|item| match item {
                SignItem::SignExpression(expression) => Some(expression.expression.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();
        // The context constrains the requested deep Sign. A Sign-valued case
        // may return a different construction whose public feature shape is
        // intentionally different (for example, an inflectional wrapper
        // around `$self`), so the result need not re-export every feature.
        Self::check_sign_context(&evaluated.sign, context, &self.ontology)?;
        let mut value = SignValue::Stored(evaluated);
        let mut rules = Vec::new();
        let stack = vec![name.to_owned()];
        for expression in expressions {
            let Expression::Case(case) = expression else {
                return Err(SystemError::InvalidSignExpression(
                    "Sign body expression must return Sign".to_owned(),
                ));
            };
            value = self.evaluate_sign_case(value, &case, &mut cases, &stack, &mut rules)?;
        }
        Ok(SignExpressionEvaluation { value, cases })
    }

    /// Evaluate one explicit callable application against an existing Sign
    /// value. This is the programmatic counterpart of writing `NAME(...)` in
    /// a Sign-valued expression; `NAME` may resolve to either a Sign or a
    /// Paradigm, and `$self`/`$slot` arguments observe `current`.
    pub fn evaluate_application(
        &self,
        current: &SignValue,
        application: &SignApplication,
    ) -> Result<SignExpressionEvaluation, SystemError> {
        conlang_observability::trace_entry!("language::system", "evaluate_application");
        let application = self
            .external_application(application)
            .map_err(SystemError::InvalidSignExpression)?;
        let mut rules = Vec::new();
        let mut cases = Vec::new();
        let value =
            self.apply_sign_application(current, &application, &[], &mut rules, &mut cases)?;
        Ok(SignExpressionEvaluation { value, cases })
    }

    /// 把一個 `DerivedToken` 跑完 token rules 與 sign-body `case:`,得到可實現的
    /// [`EvaluatedToken`]。這是 [`Self::apply_construction`] 與 [`Self::realize_phon`]
    /// 之間缺的那一段——`derive_with_context` 內部走的也是同一段。
    ///
    /// Sign-body `case` may select another stored or applied Sign. The selected
    /// identity is preserved when adapting it to the occurrence/phon pipeline.
    pub fn evaluate_token(&self, token: DerivedToken) -> Result<EvaluatedToken, SystemError> {
        conlang_observability::trace_entry!("language::system", "evaluate_token");
        let stack = vec![token.construction.clone()];
        let mut rules = Vec::new();
        let mut cases = Vec::new();
        let value = self.evaluate_applied_sign(token, &stack, &mut rules, &mut cases)?;
        self.evaluated_value_token(value)
    }

    /// **只跑到「filler 填進槽」**(§3.1:部分入口)。token rules 與 sign-body `case:`
    /// 都還沒跑,故它的結果**不能**直接餵給 `realize_phon`——要嘛接 [`Self::evaluate_token`],
    /// 要嘛整條用 [`Self::derive`]。保留公開是因為 SlotMap 變價、飽和性與槽授權的
    /// 負例本來就該在這一層驗。
    pub fn apply_construction<'a>(
        &self,
        construction: &str,
        fillers: &[SlotFiller<'a>],
        mapping: &SlotMap,
    ) -> Result<DerivedToken, SystemError> {
        conlang_observability::trace_entry!("language::system", "apply_construction");
        let names = self.external_filler_names(fillers)?;
        let mapped = Self::bind_external_fillers(fillers, &names);
        let fillers = mapped.as_slice();
        let mapped = self.external_mapping(mapping)?;
        let mapping = &mapped;
        let resolved = self.external_callable(construction)?;
        let construction = resolved.as_str();
        construction::apply_with(
            &self.effective_language,
            &self.ontology,
            construction,
            fillers,
            mapping,
        )
        .map_err(SystemError::from)
    }

    /// Supply arguments to an immutable Sign value, rebuilding from its source.
    /// Selection of an outer Paradigm is already complete.
    pub fn apply_arguments<'a>(
        &self,
        sign: &SignValue,
        additional: &[SlotFiller<'a>],
    ) -> Result<SignValue, SystemError> {
        conlang_observability::trace_entry!("language::system", "apply_arguments");
        let names = self.external_filler_names(additional)?;
        let mapped = Self::bind_external_fillers(additional, &names);
        let bound = mapped
            .iter()
            .map(|argument| {
                construction::capture_filler(
                    &self.effective_language,
                    &self.ontology,
                    argument.filler,
                )
                .map(|filler| (argument.slot.to_owned(), filler))
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.apply_bound_arguments(sign, &bound, &[], &[], &mut Vec::new(), &mut Vec::new())
    }

    pub fn recontextualize_token(
        &self,
        token: &DerivedToken,
        context: &DerivationContext,
    ) -> Result<(DerivedToken, Vec<RuleRecord>), SystemError> {
        conlang_observability::trace_entry!("language::system", "recontextualize_token");
        let mut merged = DerivationContext::new();
        for ((dim, name), value) in token.context_features() {
            merged = merged.feature(*dim, name.clone(), value.clone());
        }
        for ((dim, name), value) in context.features() {
            if let Some(existing) = token.context_features().get(&(*dim, name.clone())) {
                if existing != value {
                    return Err(SystemError::DerivationFeatureConflict {
                        dim: *dim,
                        name: name.clone(),
                        expected: value.clone(),
                        actual: existing.clone(),
                    });
                }
            }
            merged = merged.feature(*dim, name.clone(), value.clone());
        }
        let token = token.reset_to_deep();
        let token = self.apply_context(token, &merged)?;
        let (token, records, _) = self.run_token_rules(token)?;
        Self::check_context(&token, &merged)?;
        Ok((
            token,
            records.into_iter().map(|record| record.record).collect(),
        ))
    }

    fn run_token_rules(
        &self,
        mut token: DerivedToken,
    ) -> Result<(DerivedToken, Vec<UnitRuleRecord>, Vec<CaseRecord>), SystemError> {
        let unit = token.construction.clone();
        let (deferred, _) = crate::phon_parts::schedule::deferred_items(&token);
        let full_sign = token.rule_sign.clone();
        token.rule_sign.items = token
            .rule_sign
            .items
            .iter()
            .enumerate()
            .filter(|(index, _)| !deferred.contains(index))
            .map(|(_, item)| item.clone())
            .collect();
        let (mut token, records, occurrence_cases) =
            construction::evaluate_token_pipeline(token, &self.ontology).map_err(|error| {
                match error {
                    construction::TokenExpressionError::UndeclaredFeature { dim, name } => {
                        SystemError::UndeclaredDerivationFeature { dim, name }
                    }
                    construction::TokenExpressionError::FeatureOutOfDomain {
                        dim,
                        name,
                        value,
                        domain,
                    } => SystemError::DerivationFeatureOutOfDomain {
                        dim,
                        name,
                        value,
                        domain,
                    },
                    construction::TokenExpressionError::CaseDefaultMissing { context } => {
                        SystemError::CaseDefaultMissing { context }
                    }
                    construction::TokenExpressionError::Invalid(message) => {
                        SystemError::InvalidSignExpression(message)
                    }
                    construction::TokenExpressionError::Construction(error) => {
                        SystemError::Construction(error)
                    }
                }
            })?;
        token.rule_sign = full_sign;
        let trace = records
            .into_iter()
            .map(|record| UnitRuleRecord {
                unit: unit.clone(),
                record,
            })
            .collect();
        let cases = occurrence_cases
            .into_iter()
            .map(|record| CaseRecord {
                selection: CaseSelection::FirstMatch,
                branch: record.branch,
                status: match record.status {
                    construction::OccurrenceCaseStatus::Matched => CaseBranchStatus::Matched,
                    construction::OccurrenceCaseStatus::Unmatched => CaseBranchStatus::Unmatched,
                    construction::OccurrenceCaseStatus::MoreSpecificBlocked => {
                        CaseBranchStatus::MoreSpecificBlocked
                    }
                },
                source: record.source,
                diagnostic_code: record.diagnostic_code,
                paradigm: None,
            })
            .collect();
        Ok((token, trace, cases))
    }

    fn token_feature<'a>(token: &'a DerivedToken, dim: Dim, name: &str) -> Option<&'a str> {
        match dim {
            Dim::Syn => token
                .syn
                .iter()
                .find(|(path, _)| path == &format!("syn.{name}"))
                .map(|(_, value)| value.as_str()),
            Dim::Sem => token.sem.features.get(name).map(String::as_str),
            Dim::Prag => token
                .prag
                .iter()
                .find(|(path, _)| path == &format!("prag.{name}"))
                .map(|(_, value)| value.as_str()),
            Dim::Phon => None,
        }
    }

    fn apply_context(
        &self,
        token: DerivedToken,
        context: &DerivationContext,
    ) -> Result<DerivedToken, SystemError> {
        for ((dim, name), value) in context.features() {
            if !matches!(dim, Dim::Syn | Dim::Sem | Dim::Prag) {
                return Err(SystemError::UnsupportedFeatureDimension { dim: *dim });
            }
            let declaration = token
                .rule_sign
                .items
                .iter()
                .rev()
                .find_map(|item| match item {
                    SignItem::FeatureDecl(feature)
                        if feature.dim == *dim && feature.name == *name =>
                    {
                        Some(feature)
                    }
                    _ => None,
                });
            let Some(declaration) = declaration else {
                return Err(SystemError::UndeclaredDerivationFeature {
                    dim: *dim,
                    name: name.clone(),
                });
            };
            if !declaration.values.contains(value) {
                return Err(SystemError::DerivationFeatureOutOfDomain {
                    dim: *dim,
                    name: name.clone(),
                    value: value.clone(),
                    domain: declaration.values.join(", "),
                });
            }
            if let Some(actual) = Self::token_feature(&token, *dim, name) {
                if actual != value {
                    return Err(SystemError::DerivationFeatureConflict {
                        dim: *dim,
                        name: name.clone(),
                        expected: value.clone(),
                        actual: actual.to_owned(),
                    });
                }
            }
        }
        let mut output = token;
        for ((dim, name), value) in context.features() {
            if Self::token_feature(&output, *dim, name).is_some() {
                output.remember_context(*dim, name.clone(), value.clone());
                continue;
            }
            match dim {
                Dim::Syn => output.syn.push((format!("syn.{name}"), value.clone())),
                Dim::Sem => {
                    output.sem.features.insert(name.clone(), value.clone());
                }
                Dim::Prag => output.prag.push((format!("prag.{name}"), value.clone())),
                Dim::Phon => unreachable!("phon features are rejected before context injection"),
            }
            output.remember_context(*dim, name.clone(), value.clone());
        }
        Ok(output)
    }

    fn check_sign_context(
        sign: &SignDef,
        context: &DerivationContext,
        ontology: &OntologyRegistry,
    ) -> Result<(), SystemError> {
        for ((dim, name), expected) in context.features() {
            if !matches!(dim, Dim::Syn | Dim::Sem | Dim::Prag) {
                return Err(SystemError::UnsupportedFeatureDimension { dim: *dim });
            }
            let path = format!("{}.{}", dim.keyword(), name);
            let projection = sign.project(*dim, ontology);
            let actual = projection
                .defs
                .iter()
                .find(|(candidate, _)| candidate == &path)
                .map(|(_, value)| value.as_str());
            if actual != Some(expected.as_str()) {
                return Err(SystemError::DerivationFeatureConflict {
                    dim: *dim,
                    name: name.clone(),
                    expected: expected.clone(),
                    actual: actual.unwrap_or("<missing>").to_owned(),
                });
            }
        }
        Ok(())
    }

    fn check_context(token: &DerivedToken, context: &DerivationContext) -> Result<(), SystemError> {
        for ((dim, name), expected) in context.features() {
            if !matches!(dim, Dim::Syn | Dim::Sem | Dim::Prag) {
                return Err(SystemError::UnsupportedFeatureDimension { dim: *dim });
            }
            let actual = Self::token_feature(token, *dim, name);
            if actual != Some(expected.as_str()) {
                return Err(SystemError::DerivationFeatureConflict {
                    dim: *dim,
                    name: name.clone(),
                    expected: expected.clone(),
                    actual: actual.unwrap_or("<missing>").to_owned(),
                });
            }
        }
        Ok(())
    }

    pub fn derive<'a>(
        &self,
        construction: &str,
        fillers: &[SlotFiller<'a>],
        mapping: &SlotMap,
    ) -> Result<SystemDerivation, SystemError> {
        conlang_observability::trace_entry!("language::system", "derive");
        self.derive_with_context(construction, fillers, mapping, DerivationContext::new())
    }

    pub fn derive_candidates<'a>(
        &self,
        category: &str,
        fillers: &[SlotFiller<'a>],
        mapping: &SlotMap,
        context: &DerivationContext,
    ) -> Result<CandidateSet, SystemError> {
        conlang_observability::trace_entry!("language::system", "derive_candidates");
        let names = self.external_filler_names(fillers)?;
        let mapped = Self::bind_external_fillers(fillers, &names);
        let fillers = mapped.as_slice();
        let mapped = self.external_mapping(mapping)?;
        let mapping = &mapped;
        let resolved = self
            .package_scope
            .external_name(
                category,
                crate::package_scope::RefKind::Type,
                &self.language,
            )
            .and_then(|name| {
                self.instances
                    .external(&name, crate::package_scope::RefKind::Type)
            })
            .map_err(SystemError::InvalidSignExpression)?;
        let category = resolved.as_str();
        if !self.ontology.has_type(category) {
            return Err(SystemError::UnknownConstructionCategory(
                category.to_owned(),
            ));
        }
        let mut candidates = Vec::new();
        for sign in &self.effective_language.signs {
            let Some(public_name) =
                self.public_symbol_name(&sign.name, crate::LibraryExportKind::Sign)
            else {
                continue;
            };
            let effective = self.ontology.effective_sign(sign);
            if !construction::is_construction(&effective)
                || !self.ontology.sign_satisfies(&effective, category)
            {
                continue;
            }
            let applied = construction::apply_with(
                &self.effective_language,
                &self.ontology,
                &sign.name,
                fillers,
                mapping,
            );
            let token = match applied {
                Ok(token) => token,
                Err(error) => {
                    let error = SystemError::Construction(error);
                    if is_candidate_compatibility_mismatch(&error) {
                        continue;
                    }
                    return Err(error);
                }
            };
            let token = match self.apply_context(token, context) {
                Ok(token) => token,
                Err(error) if is_candidate_compatibility_mismatch(&error) => continue,
                Err(error) => return Err(error),
            };
            let mut rules = Vec::new();
            let mut cases = Vec::new();
            let stack = vec![sign.name.clone()];
            let value = match self.evaluate_applied_sign(token, &stack, &mut rules, &mut cases) {
                Ok(value) => value,
                Err(error) if is_candidate_compatibility_mismatch(&error) => continue,
                Err(error) => return Err(error),
            };
            let token = self.evaluated_value_token(value)?.into_token();
            if !token.is_saturated() {
                continue;
            }
            match Self::check_context(&token, context) {
                Ok(()) => {}
                Err(error) if is_candidate_compatibility_mismatch(&error) => continue,
                Err(error) => return Err(error),
            }
            let entrenchment = effective
                .items
                .iter()
                .rev()
                .find_map(|item| match item {
                    SignItem::Def(def) if def.path == "entrenchment" => {
                        def.value.parse::<f64>().ok()
                    }
                    _ => None,
                })
                .unwrap_or(1.0);
            if !entrenchment.is_finite() || entrenchment < 0.0 {
                return Err(SystemError::InvalidSignExpression(format!(
                    "candidate {:?} has invalid entrenchment {entrenchment}",
                    sign.name
                )));
            }
            candidates.push(ConstructionCandidate {
                id: effective.id,
                name: public_name,
                entrenchment,
            });
        }
        candidates.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(CandidateSet {
            category: category.to_owned(),
            candidates,
        })
    }

    pub fn select_candidate(
        &self,
        candidates: &CandidateSet,
        selector: CandidateSelector,
        deterministic_id: Option<&SignId>,
    ) -> Result<CandidateSelectionTrace, SystemError> {
        conlang_observability::trace_entry!("language::system", "select_candidate");
        let selected = match selector {
            CandidateSelector::Deterministic => {
                let id = deterministic_id.ok_or_else(|| SystemError::AmbiguousConstruction {
                    category: candidates.category.clone(),
                    candidates: candidates
                        .candidates
                        .iter()
                        .map(|candidate| candidate.name.clone())
                        .collect(),
                })?;
                candidates
                    .candidates
                    .iter()
                    .find(|candidate| &candidate.id == id)
                    .ok_or_else(|| SystemError::UnknownCandidate(id.clone()))?
            }
            CandidateSelector::SampleEntrenchment { seed } => {
                let weights = candidates
                    .candidates
                    .iter()
                    .map(|candidate| candidate.entrenchment)
                    .collect::<Vec<_>>();
                let sample =
                    sample_weighted_index(&weights, seed).map_err(|error| match error {
                        WeightedSampleError::Empty | WeightedSampleError::AllZero => {
                            SystemError::ZeroCandidateWeight
                        }
                        WeightedSampleError::InvalidWeight { .. } => {
                            SystemError::InvalidSignExpression(error.to_string())
                        }
                    })?;
                candidates
                    .candidates
                    .get(sample.selected_index)
                    .ok_or(SystemError::ZeroCandidateWeight)?
            }
        };
        Ok(CandidateSelectionTrace {
            seed: match selector {
                CandidateSelector::Deterministic => None,
                CandidateSelector::SampleEntrenchment { seed } => Some(seed),
            },
            ordered: candidates
                .candidates
                .iter()
                .map(|candidate| (candidate.id.clone(), candidate.entrenchment))
                .collect(),
            selected: selected.id.clone(),
        })
    }

    pub fn derive_category<'a>(
        &self,
        category: &str,
        fillers: &[SlotFiller<'a>],
        mapping: &SlotMap,
        context: DerivationContext,
    ) -> Result<SystemDerivation, SystemError> {
        conlang_observability::trace_entry!("language::system", "derive_category");
        let candidates = self.derive_candidates(category, fillers, mapping, &context)?;
        if candidates.candidates.is_empty() {
            return Err(SystemError::NoMatchingConstruction {
                category: category.to_owned(),
            });
        }
        if candidates.candidates.len() > 1 {
            return Err(SystemError::AmbiguousConstruction {
                category: category.to_owned(),
                candidates: candidates
                    .candidates
                    .iter()
                    .map(|candidate| candidate.name.clone())
                    .collect(),
            });
        }
        self.derive_with_context(&candidates.candidates[0].name, fillers, mapping, context)
    }

    /// Fully derive one Sign occurrence. Lexical Signs accept no fillers;
    /// constructions bind their declared slots. Both use the same context,
    /// Syn/Sem/Prag evaluation, realization and final phonology pipeline.
    pub fn derive_with_context<'a>(
        &self,
        construction: &str,
        fillers: &[SlotFiller<'a>],
        mapping: &SlotMap,
        context: DerivationContext,
    ) -> Result<SystemDerivation, SystemError> {
        conlang_observability::trace_entry!("language::system", "derive_with_context");
        let names = self.external_filler_names(fillers)?;
        let mapped = Self::bind_external_fillers(fillers, &names);
        let fillers = mapped.as_slice();
        let mapped = self.external_mapping(mapping)?;
        let mapping = &mapped;
        let resolved = self.external_callable(construction)?;
        let construction = resolved.as_str();
        let mut token = construction::instantiate_sign(
            &self.effective_language,
            &self.ontology,
            construction,
            fillers,
            mapping,
        )?;
        let mut occurrences = token.take_occurrence_records();
        let mut rules = occurrences
            .iter()
            .flat_map(|occurrence| {
                occurrence
                    .committed_rules
                    .iter()
                    .cloned()
                    .map(|record| UnitRuleRecord {
                        unit: occurrence.slot_path.clone(),
                        record,
                    })
            })
            .collect::<Vec<_>>();
        let token = self.apply_context(token, &context)?;
        let mut cases = occurrences
            .iter()
            .flat_map(|occurrence| occurrence.cases.iter())
            .map(|record| CaseRecord {
                selection: CaseSelection::FirstMatch,
                branch: record.branch,
                status: match record.status {
                    construction::OccurrenceCaseStatus::Matched => CaseBranchStatus::Matched,
                    construction::OccurrenceCaseStatus::Unmatched => CaseBranchStatus::Unmatched,
                    construction::OccurrenceCaseStatus::MoreSpecificBlocked => {
                        CaseBranchStatus::MoreSpecificBlocked
                    }
                },
                source: record.source,
                diagnostic_code: record.diagnostic_code,
                paradigm: None,
            })
            .collect::<Vec<_>>();
        let stack = vec![construction.to_owned()];
        let value = self.evaluate_applied_sign(token, &stack, &mut rules, &mut cases)?;
        let mut token = self.evaluated_value_token(value)?.into_token();
        Self::check_context(&token, &context)?;
        let final_occurrences = token.take_occurrence_records();
        rules.extend(final_occurrences.iter().flat_map(|occurrence| {
            occurrence
                .committed_rules
                .iter()
                .cloned()
                .map(|record| UnitRuleRecord {
                    unit: occurrence.slot_path.clone(),
                    record,
                })
        }));
        cases.extend(
            final_occurrences
                .iter()
                .flat_map(|occurrence| occurrence.cases.iter())
                .map(|record| CaseRecord {
                    selection: CaseSelection::FirstMatch,
                    branch: record.branch,
                    status: match record.status {
                        construction::OccurrenceCaseStatus::Matched => CaseBranchStatus::Matched,
                        construction::OccurrenceCaseStatus::Unmatched => {
                            CaseBranchStatus::Unmatched
                        }
                        construction::OccurrenceCaseStatus::MoreSpecificBlocked => {
                            CaseBranchStatus::MoreSpecificBlocked
                        }
                    },
                    source: record.source,
                    diagnostic_code: record.diagnostic_code,
                    paradigm: None,
                }),
        );
        occurrences.extend(final_occurrences);

        let program = self.phon_program(&token)?;
        // `token` 是上方 `evaluate_applied_sign` 解構出來的 `SignValue::Applied`。
        let evaluated = EvaluatedToken::already_evaluated(token);
        let realization = self.realize_phon(&evaluated)?;
        let mut token = evaluated.into_token();
        rules.extend(realization.nested_rules.iter().cloned());
        cases.extend(realization.cases.iter().cloned());
        token.record_realized_phon_input(realization.input.as_str().to_owned());
        token.realized_material = realization.material.clone();
        // Explicitly empty parts can yield no phonological word at all.
        let (phon_steps, surface) = if token.resolved_form.is_some()
            && realization
                .input
                .as_str()
                .chars()
                .all(|ch| ch.is_whitespace() || ch == '+')
        {
            (Vec::new(), String::new())
        } else {
            let word = tshiatun_dsl::build_phrase(&program, realization.input.as_str())
                .map_err(|error| SystemError::PhonRuntime(error.to_string()))?;
            let fallback = word.clone();
            let phon_steps = tshiatun_dsl::run_program(&program, word)
                .map_err(|error| SystemError::PhonRuntime(error.to_string()))?;
            let last = phon_steps
                .last()
                .map(|step| &step.word)
                .unwrap_or(&fallback);
            let surface = tshiatun_dsl::surface_phrase(&program, last)
                .map_err(|error| SystemError::PhonRuntime(error.to_string()))?;
            (phon_steps, surface)
        };
        let diagnostics: Vec<_> = rules
            .iter()
            .filter(|entry| entry.record.status == RuleStatus::Error)
            .map(|entry| {
                Diagnostic::new(
                    Severity::Error,
                    "RULE_RUNTIME_ERROR",
                    entry
                        .record
                        .diag
                        .clone()
                        .unwrap_or_else(|| "rule evaluation failed".to_owned()),
                )
                .with_sources(vec![DiagnosticSource {
                    owner: entry.unit.clone(),
                    path: Some(format!("rule {}", entry.record.rule_id)),
                    location: entry.record.source,
                }])
            })
            .collect();
        Ok(SystemDerivation {
            token,
            surface,
            rules,
            phon_steps,
            diagnostics,
            realization,
            occurrences,
            cases,
        })
    }
}
