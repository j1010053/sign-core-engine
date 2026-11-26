//! UI application services over workspace and persistence.
//! Debug: set `CONLANG_LOG=app::ipc::session=debug` in the host.

use crate::ipc::authoring::{
    build_authoring_catalog, ensure_authoring_revision, legal_move_options,
    resolve_authoring_statement, structured_operation,
};
use crate::ipc::model::{
    ui_error, CachedProposals, GroupingQuery, LexiconQuery, PackageSelectionInput, ProposalQuery,
    SegmentWeight, SoundChangeInput, StructuredEdit, StructuredEditInput, UiError,
};
use crate::wire::{
    AuthoringCatalogV1, AuthoringMoveOptionsV1, CatalogPackageV1, DerivationViewV1,
    EvolutionTreeV1, GroupingViewV1, IntelligibilityViewV1, LexiconViewV1, NodeDetailV1,
    PackageCatalogV1, PendingChangeV1, ProjectSummaryV1, ProposalV1, ProposalsViewV1,
    RebasePreviewV1, SegmentStatV1, SourceReconcileV1, SourceViewV1, StatsViewV1, WeightConfigV1,
    WeightEntryV1, UI_SCHEMA_V1,
};
use crate::{apply_view_command, AppError, Workspace};
use conlang_changeset::diff::diff_vector;
use conlang_changeset::evolution::{EvolutionGraph, NodeId, RebaseOutcome};
use conlang_changeset::rewrite::{AtomicRewrite, DonorScope, RuleHome, ServiceContext};
use conlang_changeset::state::EvolutionState;
use conlang_command::{LanguageCommand, ViewCommand};
use conlang_generate::{DistributionGenerator, Generator, Need, NeedOrigin, Proposal, Strategies};
use conlang_language::{LanguageDocument, LibrarySpec};
use conlang_persistence::{GraphStore, ProjectDocument, ProjectPackages};
use conlang_query::{
    derivation_family, intelligibility, project_phoneme_freq, ExploratoryHeuristicV1,
    GroupingOverride, TreeEdgeCut,
};
use conlang_stats::{load_prior_from_packages, EffectiveDistribution, Layer, WeightTable};
use std::path::Path;

#[derive(Debug)]
pub struct UiSession {
    store: GraphStore,
    workspace: Workspace,
    graph_dirty: bool,
    last_proposals: Option<CachedProposals>,
}

impl UiSession {
    /// 開啟專案。`fallback` 供沒有 `project.toml` 的舊 store。
    pub fn open(
        path: impl AsRef<Path>,
        fallback: conlang_language::LibrarySpec,
    ) -> Result<UiSession, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "open");
        let store = GraphStore::open(path.as_ref())?;
        let workspace = Workspace::open(&store, fallback)?;
        Ok(UiSession {
            store,
            workspace,
            graph_dirty: false,
            last_proposals: None,
        })
    }

    /// 從 `.lang` 建立新專案。先完整解析 source，成功後才初始化目錄。
    /// 建一個新專案。
    ///
    /// `source_path` 為 `None` ⇒ **空白專案**。空的 Language 是一等公民
    /// (P28:canonical empty root 永遠存在,四原語有處掛靠),故不必先手寫一份
    /// 佔位 `.lang`——那是把實作細節外洩給使用者。
    pub fn create(
        path: impl AsRef<Path>,
        source_path: Option<impl AsRef<Path>>,
        name: Option<String>,
        namespace: &str,
    ) -> Result<UiSession, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "create");
        let source = match &source_path {
            Some(from) => std::fs::read_to_string(from.as_ref()).map_err(UiError::of)?,
            None => String::new(),
        };
        let document =
            LanguageDocument::import_new_root(&source, namespace).map_err(UiError::of)?;
        let project_path = path.as_ref();
        if project_path.exists() {
            let mut entries = std::fs::read_dir(project_path).map_err(UiError::of)?;
            if entries.next().transpose().map_err(UiError::of)?.is_some() {
                return Err(ui_error(
                    "APP_PROJECT_NOT_EMPTY",
                    project_path.display().to_string(),
                ));
            }
        }

        let store = GraphStore::init(project_path)?;
        let libraries = LibrarySpec::default();
        let mut graph = EvolutionGraph::new(libraries.clone());
        graph.add_root(document).map_err(AppError::Evolution)?;
        store.save(&graph)?;
        let mut project = ProjectDocument::from_spec(&libraries);
        project.name = name;
        store.write_project(&project)?;
        let workspace = Workspace::open(&store, libraries)?;
        if let Some(packages) = workspace.session().packages() {
            store.write_resolved_packages_lock(packages)?;
        }
        Ok(UiSession {
            store,
            workspace,
            graph_dirty: false,
            last_proposals: None,
        })
    }

    pub fn summary(&self) -> ProjectSummaryV1 {
        conlang_observability::trace_entry!("app::ipc::session", "summary");
        let session = self.workspace.session();
        let packages = match session.packages() {
            Some(resolved) => resolved
                .intent
                .roots
                .iter()
                .map(|requirement| requirement.id.to_string())
                .collect(),
            None => {
                let spec = session.libraries();
                let mut packages: Vec<String> = spec.std.iter().map(ToString::to_string).collect();
                if let Some(natural) = &spec.natural {
                    packages.push(natural.to_string());
                }
                packages.extend(spec.plugins.iter().map(ToString::to_string));
                packages
            }
        };
        ProjectSummaryV1 {
            schema: UI_SCHEMA_V1.to_owned(),
            path: self.store.root().display().to_string(),
            name: self
                .workspace
                .project()
                .and_then(|project| project.name.clone()),
            legacy: self.workspace.project().is_none(),
            graph_dirty: self.graph_dirty,
            has_pending: self.workspace.session().pending().is_some(),
            node_count: self.workspace.session().graph().len(),
            active: self
                .workspace
                .session()
                .active()
                .map(|id| id.as_str().to_owned()),
            packages,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.graph_dirty || self.workspace.session().pending().is_some()
    }

    /// List the current offline catalog and package selection.
    pub fn package_catalog(&self) -> Result<PackageCatalogV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "package_catalog");
        let catalog = self.store.offline_package_catalog(std::iter::empty())?;
        let session = self.workspace.session();
        let (selected, declared) = match session.packages() {
            Some(resolved) => (
                resolved
                    .selection
                    .packages
                    .iter()
                    .cloned()
                    .collect::<std::collections::BTreeSet<_>>(),
                resolved
                    .intent
                    .roots
                    .iter()
                    .map(|requirement| requirement.id.clone())
                    .collect::<std::collections::BTreeSet<_>>(),
            ),
            None => {
                let spec = session.libraries();
                let selected = catalog
                    .select(spec)
                    .map_err(|error| UiError::of(AppError::Library(error)))?
                    .packages
                    .into_iter()
                    .collect();
                let declared = spec
                    .std
                    .iter()
                    .chain(spec.natural.iter())
                    .chain(spec.plugins.iter())
                    .cloned()
                    .collect();
                (selected, declared)
            }
        };
        let packages = catalog
            .packages()
            .iter()
            .map(|package| CatalogPackageV1 {
                id: package.id.to_string(),
                kind: package.id.namespace.clone(),
                version: package.version.clone(),
                source: package.source.keyword().to_owned(),
                enabled: package.enabled,
                declared: declared.contains(&package.id),
                selected: selected.contains(&package.id),
                requires: package.requires.iter().map(ToString::to_string).collect(),
            })
            .collect();
        Ok(PackageCatalogV1 {
            schema: UI_SCHEMA_V1.to_owned(),
            packages,
        })
    }

    /// Validate a new declaration against both the catalog and the complete
    /// graph before updating the individually atomic project and lock files,
    /// then reopen the session. A crash between those two writes is fail-closed:
    /// the next open reports a package-lock mismatch instead of replaying with
    /// an unpinned environment.
    pub fn configure_packages(
        &mut self,
        input: PackageSelectionInput,
    ) -> Result<ProjectSummaryV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "configure_packages");
        if self.is_dirty() {
            return Err(ui_error(
                "APP_DIRTY_PROJECT",
                "save or discard project changes before changing package libraries",
            ));
        }

        let mut project = self.workspace.project().cloned().unwrap_or_default();
        let current_v2 = !project.packages.roots.is_empty() || !project.packages.aliases.is_empty();
        let declares_v2 = input.roots.is_some() || input.aliases.is_some();
        let declares_legacy = input.legacy_shape
            || !input.std.is_empty()
            || input.natural.is_some()
            || !input.plugins.is_empty();
        if declares_v2 && declares_legacy {
            return Err(ui_error(
                "APP_PACKAGE_SELECTION_MIXED",
                "v2 roots/aliases cannot be combined with legacy std/natural/plugins",
            ));
        }
        if current_v2 && !declares_v2 {
            return Err(ui_error(
                "APP_PACKAGE_SELECTION_MIGRATION_REQUIRED",
                "a legacy package payload cannot overwrite an existing v2 project",
            ));
        }
        project.packages = if declares_v2 {
            ProjectPackages {
                roots: input.roots.unwrap_or(project.packages.roots),
                aliases: input.aliases.unwrap_or(project.packages.aliases),
                ..ProjectPackages::default()
            }
        } else {
            ProjectPackages {
                std: input.std,
                natural: input.natural,
                plugins: input.plugins,
                ..ProjectPackages::default()
            }
        };
        let intent = project.to_package_spec()?;
        let packages = self.store.resolve_packages(&intent, std::iter::empty())?;
        // This is a read-only validation pass. It catches package-lock and
        // replay incompatibilities before the declaration on disk changes.
        self.store.load_with_packages(packages.clone())?;

        let path = self.store.root().to_path_buf();
        self.store.write_project(&project)?;
        self.store.write_resolved_packages_lock(&packages)?;
        // The just-written project declaration is authoritative. The fallback
        // is observed only if `project.toml` disappears concurrently.
        let next = UiSession::open(&path, LibrarySpec::default())?;
        let summary = next.summary();
        *self = next;
        Ok(summary)
    }

    pub fn weight_config(&self) -> Result<WeightConfigV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "weight_config");
        let manual = self
            .workspace
            .project()
            .map(|project| &project.weights)
            .into_iter()
            .flatten()
            .map(|(segment, weight)| WeightEntryV1 {
                segment: segment.clone(),
                weight: *weight,
                source: "manual".to_owned(),
            })
            .collect();
        let distribution = self.effective_distribution(&[])?;
        let effective = distribution
            .resolve()
            .iter()
            .map(|(segment, weight)| WeightEntryV1 {
                segment: segment.to_owned(),
                weight,
                source: match distribution.provenance(segment) {
                    Some(Layer::Manual) => "manual",
                    Some(Layer::Imported) => "imported",
                    Some(Layer::Prior) | None => "prior",
                }
                .to_owned(),
            })
            .collect();
        Ok(WeightConfigV1 {
            schema: UI_SCHEMA_V1.to_owned(),
            declaration_source: "project.toml:weights".to_owned(),
            manual,
            effective,
        })
    }

    /// Manual weights are project authoring data and save immediately, like
    /// node metadata; they do not mutate an immutable language snapshot.
    pub fn set_weights(&mut self, entries: Vec<SegmentWeight>) -> Result<WeightConfigV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "set_weights");
        let mut weights = std::collections::BTreeMap::new();
        for entry in entries {
            let segment = entry.segment.trim();
            if segment.is_empty() || !entry.weight.is_finite() || entry.weight < 0.0 {
                return Err(ui_error(
                    "APP_INVALID_WEIGHT",
                    "segments must be non-empty and weights finite and non-negative",
                ));
            }
            if weights.insert(segment.to_owned(), entry.weight).is_some() {
                return Err(ui_error(
                    "APP_DUPLICATE_WEIGHT",
                    format!("duplicate segment {segment:?}"),
                ));
            }
        }

        let mut project =
            self.workspace.project().cloned().unwrap_or_else(|| {
                ProjectDocument::from_spec(self.workspace.session().libraries())
            });
        project.weights = weights;
        self.store.write_project(&project)?;
        self.workspace.replace_project(project);
        self.last_proposals = None;
        self.weight_config()
    }

    // ── 演化樹面板 ──────────────────────────────────────────────────────

    pub fn tree(&self) -> EvolutionTreeV1 {
        conlang_observability::trace_entry!("app::ipc::session", "tree");
        self.workspace.tree()
    }

    /// 點一個節點 → 切過去並回傳編輯頁要的東西。
    pub fn select_node(&mut self, id: &str) -> Result<NodeDetailV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "select_node");
        if self.workspace.session().pending().is_some() {
            return Err(ui_error(
                "APP_DIRTY_WORKING_COPY",
                "save or discard the pending .chg before switching nodes",
            ));
        }
        let node = NodeId::parse(id).map_err(|_| UiError {
            code: "APP_UNKNOWN_NODE".to_owned(),
            message: id.to_owned(),
        })?;
        self.workspace.session_mut().open(&node)?;
        self.last_proposals = None;
        self.node_detail()
    }

    // ── 辭典面板 ────────────────────────────────────────────────────────

    pub fn lexicon(&mut self, query: &LexiconQuery) -> Result<LexiconViewV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "lexicon");
        let (filter, view) = query.split();
        Ok(self.workspace.lexicon_view(&filter, &view)?)
    }

    // ── 節點編輯頁(**全部雜湊外**,改它們不動任何 replay 產物)──────────

    pub fn node_detail(&self) -> Result<NodeDetailV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "node_detail");
        Ok(self.workspace.node_detail(&self.store)?)
    }

    /// 改標籤。標籤不進 node-v2 雜湊,故**改名不改身分**。
    pub fn set_label(&mut self, label: Option<String>) -> Result<NodeDetailV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "set_label");
        let id = self.active()?;
        self.workspace
            .session_mut()
            .graph_mut()
            .set_label(&id, label)
            .map_err(|error| UiError::of(AppError::Evolution(error)))?;
        self.workspace.session().persist(&self.store)?;
        self.node_detail()
    }

    /// 改環境。裁定 (A):State 只在撰寫時被讀,**replay 永不看它**。
    pub fn set_state(&mut self, state: &EvolutionState) -> Result<NodeDetailV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "set_state");
        let id = self.active()?;
        self.store.write_state(&id, state)?;
        // State 只影響撰寫時提議，不影響 replay/lexicon；只清 proposal cache。
        self.last_proposals = None;
        self.node_detail()
    }

    /// 寫旁註。旁註層**正交於本體**(07 §5c):不參與 replay、不被 diff、
    /// 不約束生成。
    pub fn write_annotation(&mut self, path: &str, content: &str) -> Result<NodeDetailV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "write_annotation");
        let id = self.active()?;
        self.store.write_annotation(&id, path, content.as_bytes())?;
        self.node_detail()
    }

    pub fn read_annotation(&self, path: &str) -> Result<String, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "read_annotation");
        let id = self.active()?;
        let bytes = self.store.read_annotation(&id, path)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    // ── working copy / 演化編寫 ────────────────────────────────────────

    pub fn begin_edit(&mut self, namespace: &str) -> Result<PendingChangeV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "begin_edit");
        self.workspace.session_mut().begin_edit(namespace)?;
        self.pending_change()
    }

    pub fn pending_change(&self) -> Result<PendingChangeV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "pending_change");
        let session = self.workspace.session();
        let source = session
            .pending_source()?
            .ok_or_else(|| ui_error("APP_NO_PENDING_CHANGE", "no pending .chg"))?;
        let statements = session
            .pending()
            .map(|pending| pending.statements.len())
            .unwrap_or(0);
        let diff = session.preview_pending()?;
        Ok(PendingChangeV1 {
            schema: UI_SCHEMA_V1.to_owned(),
            source,
            statements,
            diff: diff.into(),
        })
    }

    pub fn replace_pending_source(&mut self, source: &str) -> Result<PendingChangeV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "replace_pending_source");
        self.workspace
            .session_mut()
            .replace_pending_source(source)?;
        self.pending_change()
    }

    pub fn authoring_catalog(&self) -> Result<AuthoringCatalogV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "authoring_catalog");
        let document = self.workspace.session().preview_document()?;
        let session = self.workspace.session();
        build_authoring_catalog(&document, session.libraries(), session.packages())
    }

    pub fn authoring_move_options(
        &self,
        target: &str,
        revision: &str,
    ) -> Result<AuthoringMoveOptionsV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "authoring_move_options");
        let document = self.workspace.session().preview_document()?;
        ensure_authoring_revision(&document, revision)?;
        let session = self.workspace.session();
        let catalog = build_authoring_catalog(&document, session.libraries(), session.packages())?;
        let placements = legal_move_options(
            &document,
            session.libraries(),
            session.packages(),
            &catalog,
            target,
        )?;
        Ok(AuthoringMoveOptionsV1 {
            schema: UI_SCHEMA_V1.to_owned(),
            revision: catalog.revision,
            target: target.to_owned(),
            placements,
        })
    }

    pub fn stage_structured_edit(
        &mut self,
        input: &StructuredEditInput,
    ) -> Result<PendingChangeV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "stage_structured_edit");
        let document = self.workspace.session().preview_document()?;
        ensure_authoring_revision(&document, &input.revision)?;
        let libraries = self.workspace.session().libraries().clone();
        let packages = self.workspace.session().packages();
        let catalog = build_authoring_catalog(&document, &libraries, packages)?;
        if let StructuredEdit::Move { target, placement } = &input.edit {
            let legal = legal_move_options(&document, &libraries, packages, &catalog, target)?;
            if !legal.iter().any(|candidate| {
                candidate.parent == placement.parent
                    && candidate.position == placement.position
                    && candidate.sibling == placement.sibling
            }) {
                return Err(ui_error(
                    "APP_AUTHORING_MOVE_INVALID",
                    "the selected move placement is no longer legal",
                ));
            }
        }
        let operation = structured_operation(&document, &catalog, &input.edit)?;
        let namespace = self
            .workspace
            .session()
            .pending()
            .map(|pending| pending.namespace.clone())
            .unwrap_or_else(|| format!("ui:evolve:{}", self.workspace.session().graph().len()));
        let edits =
            resolve_authoring_statement(&document, &libraries, packages, &namespace, &operation)?;
        self.workspace
            .session_mut()
            .stage_checked(&namespace, edits)?;
        self.pending_change()
    }

    pub fn stage_sound_change(
        &mut self,
        input: &SoundChangeInput,
    ) -> Result<PendingChangeV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "stage_sound_change");
        let rule = input.rule.trim();
        let home = input.home.trim();
        if rule.is_empty() {
            return Err(ui_error("APP_RULE_EMPTY", "sound-change rule is empty"));
        }
        if home.is_empty() {
            return Err(ui_error(
                "APP_RULE_HOME_EMPTY",
                "sound-change rule home is empty",
            ));
        }

        // Lower against the complete pending preview, then append and replay a
        // candidate ChangeSet. This lets a freshly inserted global trait serve
        // as the home of the very next sound change without mutating pending on
        // any failure.
        let document = self.workspace.session().preview_document()?;
        if let Some(revision) = input.revision.as_deref() {
            ensure_authoring_revision(&document, revision)?;
        }
        let session = self.workspace.session();
        let catalog = build_authoring_catalog(&document, session.libraries(), session.packages())?;
        if !catalog.rule_homes.iter().any(|choice| choice.value == home) {
            return Err(ui_error(
                "APP_RULE_HOME_UNKNOWN",
                "sound-change home must be a local global trait",
            ));
        }
        let rewrite = AtomicRewrite::SoundChange {
            home: RuleHome::Global(home.to_owned()),
            body: rule.to_owned(),
        };
        let edits = conlang_command::lower(
            &LanguageCommand::ApplyRewrite(&rewrite),
            &document,
            &Strategies::default(),
            &ServiceContext::offline(),
            &DonorScope::new(),
        )
        .map_err(UiError::of)?;
        let namespace = self
            .workspace
            .session()
            .pending()
            .map(|pending| pending.namespace.clone())
            .unwrap_or_else(|| format!("ui:evolve:{}", self.workspace.session().graph().len()));
        self.workspace
            .session_mut()
            .stage_checked(&namespace, edits)?;
        self.pending_change()
    }

    pub fn discard_last_edit(&mut self) -> Result<PendingChangeV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "discard_last_edit");
        self.workspace.session_mut().discard_last_edit()?;
        self.pending_change()
    }

    pub fn save_working_copy(&self, path: impl AsRef<Path>) -> Result<(), UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "save_working_copy");
        self.workspace.session().save_working_copy(path.as_ref())?;
        Ok(())
    }

    pub fn save_working_copy_source(
        &mut self,
        path: impl AsRef<Path>,
        source: &str,
    ) -> Result<PendingChangeV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "save_working_copy_source");
        self.workspace
            .session_mut()
            .save_working_copy_source(path.as_ref(), source)?;
        self.pending_change()
    }

    pub fn load_working_copy(
        &mut self,
        path: impl AsRef<Path>,
    ) -> Result<PendingChangeV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "load_working_copy");
        self.workspace
            .session_mut()
            .load_working_copy(path.as_ref())?;
        self.pending_change()
    }

    pub fn commit(&mut self, label: Option<String>) -> Result<NodeDetailV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "commit");
        self.workspace.session_mut().commit(label)?;
        self.workspace.drop_caches();
        self.graph_dirty = true;
        self.last_proposals = None;
        self.node_detail()
    }

    /// 明確的 graph persist 邊界；commit 本身只建立記憶體節點。
    pub fn save_project(&mut self) -> Result<ProjectSummaryV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "save_project");
        self.workspace.session().persist(&self.store)?;
        self.graph_dirty = false;
        Ok(self.summary())
    }

    pub fn undo_navigation(&mut self) -> Result<NodeDetailV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "undo_navigation");
        self.ensure_no_pending()?;
        self.workspace.session_mut().undo()?;
        self.last_proposals = None;
        self.node_detail()
    }

    pub fn redo_navigation(&mut self) -> Result<NodeDetailV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "redo_navigation");
        self.ensure_no_pending()?;
        self.workspace.session_mut().redo()?;
        self.last_proposals = None;
        self.node_detail()
    }

    pub fn remove_active_leaf(&mut self) -> Result<EvolutionTreeV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "remove_active_leaf");
        self.ensure_no_pending()?;
        let id = self.active()?;
        let has_dependents = self.workspace.session().graph().ids().any(|candidate| {
            self.workspace
                .session()
                .graph()
                .node(candidate)
                .map(|node| node.parents().iter().any(|edge| edge.from == id))
                .unwrap_or(false)
        });
        if has_dependents {
            return Err(ui_error(
                "APP_NODE_HAS_DEPENDENTS",
                "only leaf nodes can be deleted",
            ));
        }
        // Commit is intentionally memory-only until Save Project. A fresh leaf
        // therefore has no store directory to remove; persisted leaves still
        // use the explicit destructive store operation before graph mutation.
        if self.store.contains_node(&id) {
            self.store.remove_node(&id)?;
        }
        self.workspace.session_mut().remove_node(&id)?;
        self.graph_dirty = self
            .workspace
            .session()
            .graph()
            .ids()
            .any(|node| !self.store.contains_node(node));
        self.workspace.drop_caches();
        self.last_proposals = None;
        Ok(self.tree())
    }

    // ── generation / statistics ────────────────────────────────────────

    pub fn propose(&mut self, query: &ProposalQuery) -> Result<ProposalsViewV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "propose");
        if query.count == 0 || query.count > 512 {
            return Err(ui_error(
                "APP_PROPOSAL_COUNT",
                "proposal count must be between 1 and 512",
            ));
        }
        let need = Need {
            name: query.name.clone(),
            categories: query.categories.clone(),
            gloss: query.gloss.clone(),
            origin: NeedOrigin::Coined,
        };
        let distribution = self.effective_distribution(&query.weights)?.resolve();
        let compiled = self.workspace.compiled()?;
        let generated = DistributionGenerator {
            distribution: &distribution,
            template: &query.template,
            count: query.count,
            seed: query.seed,
        }
        .propose(&need, &compiled)
        .map_err(UiError::of)?;
        let proposals: Vec<Proposal> = conlang_generate::ranked(&generated)
            .into_iter()
            .cloned()
            .collect();
        let view = ProposalsViewV1 {
            schema: UI_SCHEMA_V1.to_owned(),
            node: self.active()?.as_str().to_owned(),
            proposals: proposals.iter().map(proposal_view).collect(),
        };
        self.last_proposals = Some(CachedProposals {
            query: query.clone(),
            need,
            proposals,
        });
        Ok(view)
    }

    /// 採用只 stage 到 pending `.chg`，永不偷偷 commit。
    pub fn adopt_proposal(
        &mut self,
        query: &ProposalQuery,
        index: usize,
    ) -> Result<PendingChangeV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "adopt_proposal");
        let cache = self.last_proposals.as_ref().ok_or_else(|| {
            ui_error(
                "APP_PROPOSALS_STALE",
                "generate proposals again before adopting",
            )
        })?;
        if &cache.query != query {
            return Err(ui_error(
                "APP_PROPOSALS_STALE",
                "proposal inputs changed; generate again",
            ));
        }
        let chosen =
            cache.proposals.get(index).cloned().ok_or_else(|| {
                ui_error("APP_UNKNOWN_PROPOSAL", format!("proposal index {index}"))
            })?;
        let need = cache.need.clone();
        let document = self.workspace.session().snapshot()?.clone();
        let edits = conlang_command::lower(
            &LanguageCommand::AdoptProposal {
                need: &need,
                chosen: &chosen,
            },
            &document,
            &Strategies::default(),
            &ServiceContext::offline(),
            &DonorScope::new(),
        )
        .map_err(UiError::of)?;
        if self.workspace.session().pending().is_none() {
            let namespace = format!("ui:coin:{}", self.workspace.session().graph().len());
            self.workspace.session_mut().begin_edit(&namespace)?;
        }
        self.workspace.session_mut().stage(edits)?;
        self.last_proposals = None;
        self.pending_change()
    }

    pub fn stats(&self, inventory: &[String]) -> Result<StatsViewV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "stats");
        let document = self.workspace.session().snapshot()?;
        let refs: Vec<&str> = inventory.iter().map(String::as_str).collect();
        let report = project_phoneme_freq(document.language(), &refs);
        Ok(StatsViewV1 {
            schema: UI_SCHEMA_V1.to_owned(),
            node: self.active()?.as_str().to_owned(),
            segmentation: if inventory.is_empty() {
                "per-character".to_owned()
            } else {
                "longest-match".to_owned()
            },
            sampling_source: false,
            segments: report
                .iter()
                .map(|(segment, count)| SegmentStatV1 {
                    segment: segment.to_owned(),
                    count,
                })
                .collect(),
        })
    }

    // ── analysis / views ───────────────────────────────────────────────

    pub fn grouping(&self, query: &GroupingQuery) -> Result<GroupingViewV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "grouping");
        if !query.threshold.is_finite() || query.threshold < 0.0 {
            return Err(ui_error(
                "APP_GROUP_THRESHOLD",
                "threshold must be finite and non-negative",
            ));
        }
        let view = self.store.read_view(&query.view)?;
        let override_ = GroupingOverride {
            assignments: view.assignments,
            labels: view.labels,
        };
        Ok(self.workspace.grouping_view(
            &TreeEdgeCut {
                threshold: query.threshold,
            },
            &ExploratoryHeuristicV1::suggested(),
            &override_,
        ))
    }

    pub fn assign_group(
        &self,
        query: &GroupingQuery,
        node: String,
        group: String,
    ) -> Result<GroupingViewV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "assign_group");
        let mut document = self.store.read_view(&query.view)?;
        apply_view_command(
            &mut document,
            &ViewCommand::AssignGroup {
                view: query.view.clone(),
                node,
                group,
            },
        );
        self.store.write_view(&query.view, &document)?;
        self.grouping(query)
    }

    pub fn label_group(
        &self,
        query: &GroupingQuery,
        group: String,
        label: String,
    ) -> Result<GroupingViewV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "label_group");
        let mut document = self.store.read_view(&query.view)?;
        apply_view_command(
            &mut document,
            &ViewCommand::LabelGroup {
                view: query.view.clone(),
                group,
                label,
            },
        );
        self.store.write_view(&query.view, &document)?;
        self.grouping(query)
    }

    pub fn intelligibility(
        &self,
        source: &str,
        target: &str,
    ) -> Result<IntelligibilityViewV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "intelligibility");
        let source_id = parse_node(source)?;
        let target_id = parse_node(target)?;
        let source_document = self
            .workspace
            .session()
            .graph()
            .snapshot(&source_id)
            .map_err(AppError::Evolution)?;
        let target_document = self
            .workspace
            .session()
            .graph()
            .snapshot(&target_id)
            .map_err(AppError::Evolution)?;
        let vector = diff_vector(source_document, target_document);
        Ok(IntelligibilityViewV1 {
            schema: UI_SCHEMA_V1.to_owned(),
            source: source.to_owned(),
            target: target.to_owned(),
            score: intelligibility(
                source_document,
                target_document,
                &ExploratoryHeuristicV1::suggested(),
            ),
            diff: vector.into(),
        })
    }

    pub fn derivation(&mut self, sign: &str) -> Result<DerivationViewV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "derivation");
        let node = self.active()?.as_str().to_owned();
        let compiled = self.workspace.compiled()?;
        Ok(DerivationViewV1 {
            schema: UI_SCHEMA_V1.to_owned(),
            node,
            family: derivation_family(&compiled, sign),
        })
    }

    pub fn source(&self) -> Result<SourceViewV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "source");
        let id = self.active()?;
        Ok(SourceViewV1 {
            schema: UI_SCHEMA_V1.to_owned(),
            node: id.as_str().to_owned(),
            source: self.workspace.session().snapshot()?.source(),
        })
    }

    /// 將編輯過的 canonical `.lang` 原子轉成 pending `.chg`。
    ///
    /// reconcile 與 reconstruct 都先在區域值上完成。任何 ambiguity、parse 或
    /// unsupported error 都不會碰 session；只有兩步都成功才建立 working copy。
    pub fn reconcile_source(&mut self, source: &str) -> Result<SourceReconcileV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "reconcile_source");
        self.ensure_no_pending()?;
        let before = self.workspace.session().snapshot()?.clone();
        let namespace = format!("ui:source:{}", self.workspace.session().graph().len());
        let (after, report) = conlang_changeset::reconcile::reconcile_edited_source(
            &before,
            source,
            &namespace,
            &conlang_changeset::reconcile::ReconcileHints::default(),
        )
        .map_err(UiError::of)?;
        let edits =
            conlang_changeset::reconstruct::reconstruct(&before, &after).map_err(UiError::of)?;
        if edits.is_empty() {
            return Err(ui_error(
                "APP_SOURCE_UNCHANGED",
                "the edited .lang has no semantic changes",
            ));
        }
        let primitive_edits = edits.len();

        self.workspace.session_mut().begin_edit(&namespace)?;
        self.workspace.session_mut().stage(edits)?;
        let pending = self.pending_change()?;
        Ok(SourceReconcileV1 {
            schema: UI_SCHEMA_V1.to_owned(),
            matched: report.matched.len(),
            inserted: report.inserted.len(),
            deleted: report.deleted.len(),
            primitive_edits,
            pending,
        })
    }

    /// 在圖副本上執行 rebase。即使結果是 clean，也不會改 active 或新增正式節點。
    pub fn preview_rebase(&self, node: &str, onto: &str) -> Result<RebasePreviewV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "preview_rebase");
        self.ensure_no_pending()?;
        let node = parse_node(node)?;
        let onto = parse_node(onto)?;
        let mut preview = self.workspace.session().graph().clone();
        let outcome = preview
            .rebase(&node, &onto)
            .map_err(|error| UiError::of(AppError::Evolution(error)))?;
        Ok(rebase_view(&node, &onto, outcome).0)
    }

    /// 使用者確認 preview 後才在正式圖上重跑同一 rebase。
    /// 衝突結果不會建立節點；clean 結果建立並存的新節點，舊鏈保持不動。
    pub fn apply_rebase(&mut self, node: &str, onto: &str) -> Result<RebasePreviewV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::session", "apply_rebase");
        self.ensure_no_pending()?;
        let node = parse_node(node)?;
        let onto = parse_node(onto)?;
        let outcome = self
            .workspace
            .session_mut()
            .graph_mut()
            .rebase(&node, &onto)
            .map_err(|error| UiError::of(AppError::Evolution(error)))?;
        let (view, result) = rebase_view(&node, &onto, outcome);
        if let Some(result) = result {
            self.workspace.session_mut().open(&result)?;
            self.workspace.drop_caches();
            self.graph_dirty = true;
            self.last_proposals = None;
        }
        Ok(view)
    }

    fn ensure_no_pending(&self) -> Result<(), UiError> {
        if self.workspace.session().pending().is_some() {
            return Err(ui_error(
                "APP_DIRTY_WORKING_COPY",
                "save or discard the pending .chg first",
            ));
        }
        Ok(())
    }

    fn active(&self) -> Result<NodeId, UiError> {
        self.workspace
            .session()
            .active()
            .cloned()
            .ok_or_else(|| UiError::of(AppError::NoActiveNode))
    }

    fn effective_distribution(
        &self,
        overrides: &[SegmentWeight],
    ) -> Result<EffectiveDistribution, UiError> {
        let session = self.workspace.session();
        let legacy_catalog;
        let legacy_selected;
        let packages = match session.packages() {
            Some(resolved) => resolved.packages().iter().collect::<Vec<_>>(),
            None => {
                legacy_catalog = conlang_language::library::embedded_catalog()
                    .map_err(|error| UiError::of(AppError::Library(error)))?;
                legacy_selected = legacy_catalog
                    .select(session.libraries())
                    .map_err(|error| UiError::of(AppError::Library(error)))?;
                legacy_selected
                    .packages
                    .iter()
                    .filter_map(|id| {
                        legacy_catalog
                            .packages()
                            .iter()
                            .find(|package| &package.id == id)
                    })
                    .collect::<Vec<_>>()
            }
        };
        let prior = load_prior_from_packages(&packages)
            .map_err(|error| ui_error("APP_WEIGHT_PRIOR", error.to_string()))?;
        let mut manual = WeightTable::new();
        if let Some(project) = self.workspace.project() {
            for (segment, weight) in &project.weights {
                manual.set(segment.clone(), *weight);
            }
        }
        for entry in overrides {
            if entry.segment.trim().is_empty() || !entry.weight.is_finite() || entry.weight < 0.0 {
                return Err(ui_error(
                    "APP_INVALID_WEIGHT",
                    "segments must be non-empty and weights finite and non-negative",
                ));
            }
            manual.set(entry.segment.trim(), entry.weight);
        }
        Ok(EffectiveDistribution::from_prior(prior).with_manual(manual))
    }
}

fn proposal_view(proposal: &Proposal) -> ProposalV1 {
    conlang_observability::trace_entry!("app::ipc::session", "proposal_view");
    ProposalV1 {
        phon: proposal.phon.clone(),
        score: proposal.score,
        rationale: proposal.rationale.clone(),
    }
}

fn parse_node(id: &str) -> Result<NodeId, UiError> {
    conlang_observability::trace_entry!("app::ipc::session", "parse_node");
    NodeId::parse(id).map_err(|_| ui_error("APP_UNKNOWN_NODE", id))
}

fn rebase_view(
    node: &NodeId,
    onto: &NodeId,
    outcome: RebaseOutcome,
) -> (RebasePreviewV1, Option<NodeId>) {
    let (status, statement, message, result) = match outcome {
        RebaseOutcome::Clean(id) => ("clean", None, None, Some(id)),
        RebaseOutcome::Conflict { statement, error } => {
            ("conflict", statement, Some(error.to_string()), None)
        }
        RebaseOutcome::Environment(error) => ("environment", None, Some(error.to_string()), None),
        RebaseOutcome::Broken(error) => ("broken", None, Some(error.to_string()), None),
    };
    let result_text = result.as_ref().map(|id| id.as_str().to_owned());
    (
        RebasePreviewV1 {
            schema: UI_SCHEMA_V1.to_owned(),
            node: node.as_str().to_owned(),
            onto: onto.as_str().to_owned(),
            status: status.to_owned(),
            statement,
            message,
            result: result_text,
        },
        result,
    )
}
