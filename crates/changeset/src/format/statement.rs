//! Atomic statement validation and commit.
//! Debug: set `CONLANG_LOG=changeset::format::statement=debug` in the host.

use crate::edit::apply_structural;
use crate::edit::model::{EditError, LanguageDiff, PrimitiveEdit};
use crate::edit::snapshot::primitive_record;
use crate::format::locks::identity_manifest_digest;
use crate::format::model::{ReplayError, StatementRecord};
use conlang_language::{
    check_document, check_document_with_packages, LanguageDocument, LibrarySpec, ResolvedPackages,
    ValidationReport,
};

pub(crate) fn apply_statement_structural(
    source: &LanguageDocument,
    ordinal: u64,
    edits: &[PrimitiveEdit],
    libraries: &LibrarySpec,
) -> Result<(LanguageDocument, StatementRecord), ReplayError> {
    conlang_observability::trace_entry!(
        "changeset::format::statement",
        "apply_statement_structural"
    );
    apply_statement_structural_impl(source, ordinal, edits, |candidate| {
        check_document(candidate, libraries)
    })
}

pub(crate) fn apply_statement_structural_with_packages(
    source: &LanguageDocument,
    ordinal: u64,
    edits: &[PrimitiveEdit],
    packages: &ResolvedPackages,
) -> Result<(LanguageDocument, StatementRecord), ReplayError> {
    conlang_observability::trace_entry!(
        "changeset::format::statement",
        "apply_statement_structural_with_packages"
    );
    apply_statement_structural_impl(source, ordinal, edits, |candidate| {
        check_document_with_packages(candidate, packages)
    })
}

pub(crate) fn apply_statement_structural_impl(
    source: &LanguageDocument,
    ordinal: u64,
    edits: &[PrimitiveEdit],
    validate: impl FnOnce(&LanguageDocument) -> ValidationReport,
) -> Result<(LanguageDocument, StatementRecord), ReplayError> {
    conlang_observability::trace_entry!(
        "changeset::format::statement",
        "apply_statement_structural_impl"
    );
    let before = source.clone();
    let mut candidate = source.clone();
    let mut transitions = Vec::new();
    for edit in edits {
        let previous = candidate.clone();
        candidate = apply_structural(candidate, edit)
            .map_err(|source| ReplayError::Statement { ordinal, source })?;
        transitions.push((previous, edit));
    }
    let validation = validate(&candidate);
    if validation.has_errors() {
        return Err(ReplayError::Statement {
            ordinal,
            source: EditError::Validation(Box::new(validation)),
        });
    }
    let records = transitions
        .into_iter()
        .map(|(previous, edit)| primitive_record(&previous, &candidate, edit, &validation))
        .collect();
    let identities_sha256 = identity_manifest_digest(&candidate)?;
    Ok((
        candidate.clone(),
        StatementRecord {
            ordinal,
            records,
            diff: LanguageDiff::between(&before, &candidate),
            source_sha256: candidate.identities().source_sha256.clone(),
            identities_sha256,
        },
    ))
}
