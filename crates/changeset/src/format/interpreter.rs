//! Replay orchestration and lazy compilation.
//! Debug: set `CONLANG_LOG=changeset::format::interpreter=debug` in the host.

use crate::edit::model::{LanguageDiff, PrimitiveEdit};
use crate::format::locks::{verify_base_and_locks, verify_base_and_locks_with_packages};
use crate::format::model::{
    LibraryLock, ReplayError, ReplayOutcome, ResolvedChangeSet, ResolvedStatement, StatementRecord,
};
use crate::format::statement::{
    apply_statement_structural, apply_statement_structural_with_packages,
};
use conlang_language::{
    compile_document, CompiledSystem, LanguageDocument, LibrarySpec, ResolvedPackages,
};

#[derive(Debug, Clone)]
pub(crate) enum ChangePackageRuntime {
    Legacy(LibrarySpec),
    Resolved(ResolvedPackages),
}

impl ChangePackageRuntime {
    fn apply_statement(
        &self,
        document: &LanguageDocument,
        ordinal: u64,
        edits: &[PrimitiveEdit],
    ) -> Result<(LanguageDocument, StatementRecord), ReplayError> {
        match self {
            Self::Legacy(spec) => apply_statement_structural(document, ordinal, edits, spec),
            Self::Resolved(packages) => {
                apply_statement_structural_with_packages(document, ordinal, edits, packages)
            }
        }
    }

    fn verify(
        &self,
        base: &LanguageDocument,
        source: &str,
        identities: &str,
        locks: &[LibraryLock],
        aliases: Option<&str>,
    ) -> Result<(), ReplayError> {
        match self {
            Self::Legacy(spec) => {
                verify_base_and_locks(base, spec, source, identities, locks, aliases)
            }
            Self::Resolved(packages) => verify_base_and_locks_with_packages(
                base, packages, source, identities, locks, aliases,
            ),
        }
    }

    fn compile(&self, document: &LanguageDocument) -> Result<CompiledSystem, ReplayError> {
        match self {
            Self::Legacy(spec) => Ok(compile_document(document, spec)?),
            Self::Resolved(packages) => Ok(conlang_language::compile_document_with_packages(
                document, packages,
            )?),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChangeInterpreter {
    pub(crate) base: LanguageDocument,
    pub(crate) packages: ChangePackageRuntime,
    pub(crate) namespace: String,
}

impl ChangeInterpreter {
    pub fn new(
        base: LanguageDocument,
        libraries: LibrarySpec,
        namespace: impl Into<String>,
    ) -> Result<ChangeInterpreter, ReplayError> {
        let namespace = namespace.into();
        let _ = base.fork(namespace.clone())?;
        Ok(ChangeInterpreter {
            base,
            packages: ChangePackageRuntime::Legacy(libraries),
            namespace,
        })
    }

    pub fn with_packages(
        base: LanguageDocument,
        packages: ResolvedPackages,
        namespace: impl Into<String>,
    ) -> Result<ChangeInterpreter, ReplayError> {
        conlang_observability::trace_entry!("changeset::format::interpreter", "with_packages");
        let namespace = namespace.into();
        let _ = base.fork(namespace.clone())?;
        Ok(ChangeInterpreter {
            base,
            packages: ChangePackageRuntime::Resolved(packages),
            namespace,
        })
    }

    pub fn apply_statement(
        &self,
        document: &LanguageDocument,
        statement: &ResolvedStatement,
    ) -> Result<(LanguageDocument, StatementRecord), ReplayError> {
        conlang_observability::trace_entry!("changeset::format::interpreter", "apply_statement");
        if document.identities().active_namespace != self.namespace {
            return Err(ReplayError::NamespaceMismatch(
                document.identities().active_namespace.clone(),
            ));
        }
        self.packages
            .apply_statement(document, statement.ordinal, &statement.edits)
    }

    pub fn run(&self, changeset: &ResolvedChangeSet) -> Result<ReplayOutcome, ReplayError> {
        conlang_observability::trace_entry!("changeset::format::interpreter", "run");
        if changeset.namespace != self.namespace {
            return Err(ReplayError::NamespaceMismatch(changeset.namespace.clone()));
        }
        self.packages.verify(
            &self.base,
            &changeset.base_source,
            &changeset.base_identities,
            &changeset.libraries,
            changeset.package_aliases.as_deref(),
        )?;
        let mut document = self.base.fork(self.namespace.clone())?;
        let before = document.clone();
        let mut records = Vec::new();
        for statement in &changeset.statements {
            let (next, record) = self.apply_statement(&document, statement)?;
            document = next;
            records.push(record);
        }
        Ok(ReplayOutcome {
            diff: LanguageDiff::between(&before, &document),
            document,
            records,
        })
    }
}

#[derive(Debug)]
pub struct ChangeSession {
    pub(crate) document: LanguageDocument,
    pub(crate) packages: ChangePackageRuntime,
    pub(crate) dirty: bool,
    pub(crate) compiled: Option<CompiledSystem>,
    pub(crate) compile_count: u64,
}

impl ChangeSession {
    pub fn new(document: LanguageDocument, libraries: LibrarySpec) -> ChangeSession {
        ChangeSession {
            document,
            packages: ChangePackageRuntime::Legacy(libraries),
            dirty: true,
            compiled: None,
            compile_count: 0,
        }
    }

    pub fn with_packages(document: LanguageDocument, packages: ResolvedPackages) -> ChangeSession {
        ChangeSession {
            document,
            packages: ChangePackageRuntime::Resolved(packages),
            dirty: true,
            compiled: None,
            compile_count: 0,
        }
    }

    pub fn document(&self) -> &LanguageDocument {
        &self.document
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn compile_count(&self) -> u64 {
        self.compile_count
    }

    pub fn commit(&mut self, document: LanguageDocument) {
        self.document = document;
        self.dirty = true;
        self.compiled = None;
    }

    pub fn apply_statement(
        &mut self,
        interpreter: &ChangeInterpreter,
        statement: &ResolvedStatement,
    ) -> Result<StatementRecord, ReplayError> {
        conlang_observability::trace_entry!("changeset::format::interpreter", "apply_statement");
        let (document, record) = interpreter.apply_statement(&self.document, statement)?;
        self.commit(document);
        Ok(record)
    }

    pub fn compiled_system(&mut self) -> Result<&CompiledSystem, ReplayError> {
        conlang_observability::trace_entry!("changeset::format::interpreter", "compiled_system");
        if self.dirty || self.compiled.is_none() {
            let compiled = self.packages.compile(&self.document)?;
            self.compiled = Some(compiled);
            self.compile_count += 1;
            self.dirty = false;
        }
        Ok(self.compiled.as_ref().expect("compiled cache populated"))
    }
}
