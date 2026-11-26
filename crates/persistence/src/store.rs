//! Evolution graph repository and snapshot serialization.
//! Debug: set `CONLANG_LOG=persistence::store=debug` in the host.

use crate::error::StoreError;
use crate::filesystem::{
    annotation_target, atomic_write, checked_relative, collect_files, create_dir_all, ensure_same,
    join_package_files, json_bytes, path_to_slash_string, read_bytes, read_json, read_utf8_file,
    remove_dir_all, remove_file, require_directory, require_node_dir, write_new_file,
};
use crate::packages::{
    discover_package_manifests, read_manifest_files, read_optional_manifest_file, VendoredManifest,
};
use crate::project::{NodeConfig, PackagesLock, ProjectDocument, RawPackagesLock, ViewDocument};
use conlang_changeset::evolution::{
    Edge, EvolutionError, EvolutionGraph, Nativization, NodeId, PersistedNode,
};
use conlang_changeset::state::EvolutionState;
use conlang_language::{
    sha256_hex, Language, LanguageDocument, LibraryCatalog, LibrarySpec, PackageResolver,
    PackageSource, PackageSources, PackageSpec, ResolvedPackages,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Component, Path, PathBuf};

const STORE_FORMAT: &str = "conlang-evolution-store/v1\n";

const SNAPSHOT_SCHEMA: &str = "conlang-snapshot-manifest/v1";

const EDGES_SCHEMA: &str = "conlang-node-edges/v1";

#[derive(Debug, Clone)]
pub struct GraphStore {
    root: PathBuf,
}

impl GraphStore {
    /// Initialize a store or reopen an existing store with the same schema.
    pub fn init(path: impl AsRef<Path>) -> Result<GraphStore, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "init");
        let root = path.as_ref().to_path_buf();
        create_dir_all(&root)?;
        let store = GraphStore { root };
        create_dir_all(&store.objects_dir())?;
        create_dir_all(&store.nodes_dir())?;
        create_dir_all(&store.packages_dir())?;
        let format = store.root.join("format");
        if format.exists() {
            store.validate_format()?;
        } else {
            write_new_file(&format, STORE_FORMAT.as_bytes())?;
        }
        Ok(store)
    }

    /// Open an initialized store without creating missing structure.
    pub fn open(path: impl AsRef<Path>) -> Result<GraphStore, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "open");
        let store = GraphStore {
            root: path.as_ref().to_path_buf(),
        };
        store.validate_format()?;
        require_directory(&store.objects_dir())?;
        require_directory(&store.nodes_dir())?;
        Ok(store)
    }

    /// Resolve an authoring directory's project.toml and vendored packages without
    /// creating a graph store, snapshots, or locks. Existing locks are verified.
    pub fn resolve_authoring_packages(
        path: impl AsRef<Path>,
    ) -> Result<ResolvedPackages, StoreError> {
        let store = GraphStore {
            root: path.as_ref().to_path_buf(),
        };
        let project = store.read_project()?.ok_or_else(|| {
            StoreError::Format("authoring directory requires project.toml".into())
        })?;
        store.resolve_project_packages(&project, std::iter::empty())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 已存節點的目錄清單(排序後,跳過 `.` 開頭的暫存目錄)。
    ///
    /// `save` 的過期檢查與 `load` 共用同一份列舉——兩邊若各寫一套,
    /// 「store 裡有什麼」就有兩個答案。
    fn stored_node_dirs(&self) -> Result<Vec<PathBuf>, StoreError> {
        let mut entries = fs::read_dir(self.nodes_dir()).map_err(|source| StoreError::Io {
            path: self.nodes_dir(),
            source,
        })?;
        let mut directories = Vec::new();
        while let Some(entry) = entries
            .next()
            .transpose()
            .map_err(|source| StoreError::Io {
                path: self.nodes_dir(),
                source,
            })?
        {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            let file_type = entry.file_type().map_err(|source| StoreError::Io {
                path: entry.path(),
                source,
            })?;
            if !file_type.is_dir() {
                return Err(StoreError::Format(format!(
                    "unexpected non-directory under nodes/: {:?}",
                    name
                )));
            }
            directories.push(entry.path());
        }
        directories.sort();
        Ok(directories)
    }

    /// 已存節點的 id 清單。
    fn stored_node_ids(&self) -> Result<Vec<String>, StoreError> {
        self.stored_node_dirs()?
            .into_iter()
            .map(|directory| {
                directory
                    .file_name()
                    .and_then(OsStr::to_str)
                    .map(str::to_owned)
                    .ok_or_else(|| StoreError::Format("node directory is not UTF-8".to_owned()))
            })
            .collect()
    }

    /// Append every graph node to the content-addressed store.
    ///
    /// Existing immutable node files must match byte-for-byte. Config is the
    /// only file updated; arbitrary existing preferences and annotations are
    /// preserved while the graph's current label is synchronized.
    ///
    /// # append-only,但**不靜默**
    ///
    /// 本方法只新增,不刪除。若 store 裡有節點而傳進來的圖沒有,回
    /// [`StoreError::StaleNode`] 而非默默略過——後者會讓「從圖裡移除節點 →
    /// `save`」看起來成功,而 `load`(以 `nodes/` 的目錄內容為準)又把它讀回來。
    /// 要真的刪,呼叫 [`remove_node`](Self::remove_node)。
    ///
    /// 檢查在寫入**之前**做,故被擋下時 store 未被動過。
    pub fn save(&self, graph: &EvolutionGraph) -> Result<(), StoreError> {
        conlang_observability::trace_entry!("persistence::store", "save");
        graph.verify_all()?;
        let known: std::collections::BTreeSet<&str> = graph.ids().map(NodeId::as_str).collect();
        for stored in self.stored_node_ids()? {
            if !known.contains(stored.as_str()) {
                return Err(StoreError::StaleNode { node: stored });
            }
        }
        for id in graph.ids() {
            let node = graph
                .node(id)
                .ok_or_else(|| EvolutionError::UnknownNode(id.clone()))?;
            let manifest = self.persist_snapshot(node.snapshot(), node.nativization())?;
            let edges = self.persist_edges(node.parents())?;
            let manifest_bytes = json_bytes(&manifest)?;
            let edges_bytes = json_bytes(&edges)?;
            let node_dir = self.node_dir(id);
            if node_dir.exists() {
                ensure_same(&node_dir.join("manifest"), &manifest_bytes, id, "manifest")?;
                ensure_same(&node_dir.join("edges"), &edges_bytes, id, "edges")?;
                let mut config = self.read_config(id)?;
                config.label = node.label().map(str::to_owned);
                atomic_write(&node_dir.join("config"), &json_bytes(&config)?)?;
                continue;
            }

            let temporary = self.nodes_dir().join(format!(".{}.tmp", id.as_str()));
            if temporary.exists() {
                remove_dir_all(&temporary)?;
            }
            create_dir_all(&temporary)?;
            write_new_file(&temporary.join("manifest"), &manifest_bytes)?;
            write_new_file(&temporary.join("edges"), &edges_bytes)?;
            write_new_file(
                &temporary.join("config"),
                &json_bytes(&NodeConfig {
                    label: node.label().map(str::to_owned),
                    preferences: BTreeMap::new(),
                })?,
            )?;
            create_dir_all(&temporary.join("annotation"))?;
            fs::rename(&temporary, &node_dir).map_err(|source| StoreError::Io {
                path: node_dir,
                source,
            })?;
        }
        Ok(())
    }

    /// Load and fsck every node currently stored in `nodes/`.
    ///
    /// `libraries` is deliberately injected by the host. Library locks inside
    /// `.chg` remain the authority for replay compatibility; no state-changing
    /// dependency is smuggled through hash-external P64 config.
    pub fn load(&self, libraries: LibrarySpec) -> Result<EvolutionGraph, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "load");
        Ok(EvolutionGraph::restore(libraries, self.load_records()?)?)
    }

    /// Load through package-loader v2, preserving the already-resolved exact
    /// package context for replay instead of rediscovering dependencies.
    pub fn load_with_packages(
        &self,
        packages: ResolvedPackages,
    ) -> Result<EvolutionGraph, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "load_with_packages");
        Ok(EvolutionGraph::restore_with_packages(
            packages,
            self.load_records()?,
        )?)
    }

    fn load_records(&self) -> Result<Vec<PersistedNode>, StoreError> {
        let directories = self.stored_node_dirs()?;

        let mut records = Vec::with_capacity(directories.len());
        for directory in directories {
            let stored_id = directory
                .file_name()
                .and_then(OsStr::to_str)
                .ok_or_else(|| StoreError::Format("node directory is not UTF-8".to_owned()))?;
            let id = NodeId::parse(stored_id)?;
            let manifest: SnapshotManifest = read_json(&directory.join("manifest"))?;
            if manifest.schema != SNAPSHOT_SCHEMA {
                return Err(StoreError::Format(format!(
                    "{} has snapshot schema {:?}",
                    id, manifest.schema
                )));
            }
            let edges: EdgeManifest = read_json(&directory.join("edges"))?;
            if edges.schema != EDGES_SCHEMA {
                return Err(StoreError::Format(format!(
                    "{} has edge schema {:?}",
                    id, edges.schema
                )));
            }
            let config: NodeConfig = read_json(&directory.join("config"))?;
            let snapshot = self.materialize_snapshot(&manifest)?;
            let parents = self.materialize_edges(&edges)?;
            records.push(PersistedNode {
                id,
                parents,
                snapshot,
                nativization: manifest.nativization.into(),
                label: config.label,
            });
        }
        Ok(records)
    }

    /// 從 store 刪掉一個節點的整個資料夾。**只有葉節點可刪**。
    ///
    /// 這是唯一的破壞性操作,故刻意做成顯式呼叫而非 `save` 的副作用
    /// (見 [`StoreError::StaleNode`])。
    ///
    /// - 若 store 裡還有節點以它為 parent(含引用邊),回
    ///   [`StoreError::NodeHasDependents`]——子節點的 id 由 parents 的 id 算出,
    ///   父節點消失後 `load` 會直接拒收(`PersistedParentMissing`);
    /// - `manifest`/`edges`/`config`/`state`/`annotation/` 一併刪除;
    /// - **`objects/` 不動**:它是內容定址且跨節點共用,刪掉會破壞別的節點。
    ///   孤兒 object 是無害的空間佔用,回收另計。
    ///
    /// 呼叫端通常要與 `EvolutionGraph::remove_node` 成對使用,否則下一次
    /// `save` 會把它寫回去。
    pub fn remove_node(&self, id: &NodeId) -> Result<(), StoreError> {
        conlang_observability::trace_entry!("persistence::store", "remove_node");
        let node_dir = self.node_dir(id);
        if !node_dir.exists() {
            return Err(StoreError::Format(format!("unknown node {id}")));
        }
        for directory in self.stored_node_dirs()? {
            if directory == node_dir {
                continue;
            }
            let edges: EdgeManifest = read_json(&directory.join("edges"))?;
            if edges.edges.iter().any(|edge| edge.from == id.as_str()) {
                let dependent = directory
                    .file_name()
                    .and_then(OsStr::to_str)
                    .unwrap_or("<non-utf8>")
                    .to_owned();
                return Err(StoreError::NodeHasDependents {
                    node: id.as_str().to_owned(),
                    dependent,
                });
            }
        }
        remove_dir_all(&node_dir)
    }

    /// Whether this node already has a persistence entry.
    ///
    /// A freshly committed app node intentionally exists only in the in-memory
    /// graph until Save Project. Callers use this distinction to avoid treating
    /// an unpersisted leaf as a corrupt or unknown stored node.
    pub fn contains_node(&self, id: &NodeId) -> bool {
        self.node_dir(id).exists()
    }

    /// 讀節點的 State(外部環境)。**雜湊外**,不存在時回預設空值。
    ///
    /// 裁定 (A):State 只在撰寫時被讀,**replay 不看它**——故它與
    /// `manifest`/`edges` 分檔、不進 node-v2 雜湊,可自由編輯而不影響
    /// 任何既有節點的重放產物。
    pub fn read_state(&self, id: &NodeId) -> Result<EvolutionState, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "read_state");
        let path = self.node_dir(id).join("state");
        if !path.exists() {
            return Ok(EvolutionState::default());
        }
        read_json(&path)
    }

    pub fn write_state(&self, id: &NodeId, state: &EvolutionState) -> Result<(), StoreError> {
        conlang_observability::trace_entry!("persistence::store", "write_state");
        atomic_write(&self.node_dir(id).join("state"), &json_bytes(state)?)
    }

    // ── views/(R4:一套一檔)────────────────────────────────────────────
    //
    // **這是資料層 API,不是 UI 的。** 本 crate 刻意**不認得** `ViewCommand`
    // ——那是應用層的意圖型別;persistence 只擁有「檔案裡放什麼、怎麼讀寫」。
    // 由 app 負責把意圖翻成對 [`ViewDocument`] 的修改再交回來寫。
    //
    // 若反過來讓 persistence 直接吃 command,格式層就會隨 UI 的意圖集合一起長,
    // 而那正是 §2.2「app 不得自行定義第二套格式」想避免的鏡像錯誤。

    // ── project.toml(R3 的 import 表)────────────────────────────────

    /// 讀專案宣告。**不存在時回 `None`,不是錯誤。**
    ///
    /// `None` 與「空的宣告」是兩件事:前者表示「這個目錄沒有專案宣告,
    /// 沿用呼叫端的預設」,後者表示「明確宣告不載入任何套件」。
    /// 分不開的話,升級後既有的 store 目錄就會突然變成「什麼都不載入」。
    pub fn read_project(&self) -> Result<Option<ProjectDocument>, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "read_project");
        let path = self.project_path();
        if !path.exists() {
            return Ok(None);
        }
        let text = fs::read_to_string(&path).map_err(|source| StoreError::Io {
            path: path.clone(),
            source,
        })?;
        let project: ProjectDocument =
            toml::from_str(&text).map_err(|error| StoreError::ProjectFormat(error.to_string()))?;
        project.packages.validate_format()?;
        Ok(Some(project))
    }

    pub fn write_project(&self, project: &ProjectDocument) -> Result<(), StoreError> {
        conlang_observability::trace_entry!("persistence::store", "write_project");
        project.packages.validate_format()?;
        let text = toml::to_string_pretty(project)
            .map_err(|error| StoreError::ProjectFormat(error.to_string()))?;
        atomic_write(&self.project_path(), text.as_bytes())
    }

    /// 這個專案要載入的套件組合。
    ///
    /// 沒有 `project.toml` 時回 `fallback`——**既有的 store 目錄照樣打得開**,
    /// 不製造遷移斷點。
    pub fn library_spec_or(&self, fallback: LibrarySpec) -> Result<LibrarySpec, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "library_spec_or");
        match self.read_project()? {
            Some(project) => project.to_spec(),
            None => Ok(fallback),
        }
    }

    /// Read package-loader v2 project intent, using `fallback` only when the
    /// project has no `project.toml` at all.
    pub fn package_spec_or(&self, fallback: PackageSpec) -> Result<PackageSpec, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "package_spec_or");
        match self.read_project()? {
            Some(project) => project.to_package_spec(),
            None => Ok(fallback),
        }
    }

    fn project_path(&self) -> PathBuf {
        self.root.join("project.toml")
    }

    /// Read the exact dependency resolution used by this project. Absence is
    /// distinct from an empty lock and lets callers perform first resolution.
    pub fn read_packages_lock(&self) -> Result<Option<PackagesLock>, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "read_packages_lock");
        let path = self.packages_lock_path();
        if !path.exists() {
            return Ok(None);
        }
        let raw: RawPackagesLock = read_json(&path)?;
        Ok(Some(PackagesLock::try_from(raw)?))
    }

    /// Atomically replace the lock with a canonical, package-id-sorted
    /// document. Readers observe either the complete previous file or the
    /// complete replacement, never a remove-then-create gap.
    pub fn write_packages_lock(&self, lock: &PackagesLock) -> Result<(), StoreError> {
        conlang_observability::trace_entry!("persistence::store", "write_packages_lock");
        let mut canonical = lock.clone();
        canonical.validate()?;
        canonical.sort_canonical();
        let raw = RawPackagesLock::from(&canonical);
        atomic_write(&self.packages_lock_path(), &json_bytes(&raw)?)
    }

    /// Persist the same immutable resolver result consumed by compile/check.
    pub fn write_resolved_packages_lock(
        &self,
        resolved: &ResolvedPackages,
    ) -> Result<PackagesLock, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "write_resolved_packages_lock");
        let lock = PackagesLock::from_resolved(resolved);
        self.write_packages_lock(&lock)?;
        Ok(lock)
    }

    /// Load every vendored v2 package below `<store>/packages` without network
    /// access. Manifest order is preserved within each package; package order
    /// is canonical by project-relative manifest path.
    pub fn read_vendored_packages(&self) -> Result<Vec<PackageSources>, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "read_vendored_packages");
        let packages_dir = self.packages_dir();
        if !packages_dir.exists() {
            return Ok(Vec::new());
        }
        let mut manifests = Vec::new();
        discover_package_manifests(&packages_dir, &mut manifests)?;
        manifests.sort();

        manifests
            .into_iter()
            .map(|manifest_path| {
                let package_root = manifest_path.parent().ok_or_else(|| {
                    StoreError::Format(format!(
                        "package manifest has no parent: {}",
                        manifest_path.display()
                    ))
                })?;
                let config = read_utf8_file(&manifest_path)?;
                let routing: VendoredManifest = toml::from_str(&config).map_err(|error| {
                    StoreError::Format(format!(
                        "invalid vendored package manifest {}: {error}",
                        manifest_path.display()
                    ))
                })?;
                if routing.schema != 2 {
                    return Err(StoreError::Format(format!(
                        "vendored package manifest {} must use schema 2",
                        manifest_path.display()
                    )));
                }

                let exports = read_optional_manifest_file(
                    package_root,
                    &manifest_path,
                    "exports",
                    &routing.exports,
                )?
                .map(|file| file.source)
                .unwrap_or_default();
                let tables = read_optional_manifest_file(
                    package_root,
                    &manifest_path,
                    "tables",
                    &routing.tables,
                )?
                .map(|file| file.source)
                .unwrap_or_default();
                let code_files =
                    read_manifest_files(package_root, &manifest_path, "code", &routing.code)?;
                let functions = read_manifest_files(
                    package_root,
                    &manifest_path,
                    "functions",
                    &routing.functions,
                )?;
                let data_files =
                    read_manifest_files(package_root, &manifest_path, "data", &routing.data)?;
                let relative_root = package_root.strip_prefix(&self.root).map_err(|_| {
                    StoreError::Format(format!(
                        "vendored package escaped store root: {}",
                        package_root.display()
                    ))
                })?;
                let source = path_to_slash_string(relative_root).ok_or_else(|| {
                    StoreError::Format(format!(
                        "vendored package path is not UTF-8: {}",
                        relative_root.display()
                    ))
                })?;

                Ok(PackageSources {
                    config,
                    exports,
                    tables,
                    code: join_package_files(&code_files),
                    functions,
                    data: join_package_files(&data_files),
                    data_files,
                    source: PackageSource::Vendored(source),
                })
            })
            .collect()
    }

    /// Compose the offline resolver catalog in deterministic precedence order:
    /// project-vendored, caller-provided installed cache, shipped embedded.
    pub fn offline_package_catalog(
        &self,
        installed: impl IntoIterator<Item = PackageSources>,
    ) -> Result<LibraryCatalog, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "offline_package_catalog");
        Ok(LibraryCatalog::with_source_precedence(
            self.read_vendored_packages()?,
            installed,
        )?)
    }

    /// Resolve explicit v2 intent through the host's offline source chain.
    pub fn resolve_packages(
        &self,
        spec: &PackageSpec,
        installed: impl IntoIterator<Item = PackageSources>,
    ) -> Result<ResolvedPackages, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "resolve_packages");
        Ok(self.offline_package_catalog(installed)?.resolve(spec)?)
    }

    /// Resolve package intent stored in one already-read project document.
    pub fn resolve_project_packages(
        &self,
        project: &ProjectDocument,
        installed: impl IntoIterator<Item = PackageSources>,
    ) -> Result<ResolvedPackages, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "resolve_project_packages");
        let resolved = self.resolve_packages(&project.to_package_spec()?, installed)?;
        if let Some(lock) = self.read_packages_lock()? {
            lock.verify_resolved(&resolved)?;
        }
        Ok(resolved)
    }

    fn packages_lock_path(&self) -> PathBuf {
        self.root.join("packages.lock.json")
    }

    fn packages_dir(&self) -> PathBuf {
        self.root.join("packages")
    }

    /// 一個視角檔的內容。`views/<name>.json`。
    ///
    /// 專案根 == store 根(R1),故它與 `objects/`、`nodes/` 同層。
    pub fn read_view(&self, name: &str) -> Result<ViewDocument, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "read_view");
        let path = self.view_path(name)?;
        if !path.exists() {
            return Ok(ViewDocument::default());
        }
        read_json(&path)
    }

    pub fn write_view(&self, name: &str, view: &ViewDocument) -> Result<(), StoreError> {
        conlang_observability::trace_entry!("persistence::store", "write_view");
        let path = self.view_path(name)?;
        create_dir_all(&self.views_dir())?;
        atomic_write(&path, &json_bytes(view)?)
    }

    /// 已存在的視角名,排序後。
    pub fn list_views(&self) -> Result<Vec<String>, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "list_views");
        let dir = self.views_dir();
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut names = Vec::new();
        let entries = fs::read_dir(&dir).map_err(|source| StoreError::Io {
            path: dir.clone(),
            source,
        })?;
        for entry in entries {
            let entry = entry.map_err(|source| StoreError::Io {
                path: dir.clone(),
                source,
            })?;
            let file = entry.file_name();
            let Some(name) = file.to_str().and_then(|n| n.strip_suffix(".json")) else {
                continue;
            };
            names.push(name.to_owned());
        }
        names.sort();
        Ok(names)
    }

    pub fn remove_view(&self, name: &str) -> Result<(), StoreError> {
        conlang_observability::trace_entry!("persistence::store", "remove_view");
        let path = self.view_path(name)?;
        if path.exists() {
            remove_file(&path)?;
        }
        Ok(())
    }

    fn views_dir(&self) -> PathBuf {
        self.root.join("views")
    }

    /// 視角名必須是單一路徑段——`../` 之類會逃出專案根。
    fn view_path(&self, name: &str) -> Result<PathBuf, StoreError> {
        let candidate = Path::new(name);
        let mut parts = candidate.components();
        match (parts.next(), parts.next()) {
            (Some(Component::Normal(_)), None) if !name.is_empty() => {}
            _ => return Err(StoreError::InvalidViewName(name.to_owned())),
        }
        Ok(self.views_dir().join(format!("{name}.json")))
    }

    pub fn read_config(&self, id: &NodeId) -> Result<NodeConfig, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "read_config");
        read_json(&self.node_dir(id).join("config"))
    }

    /// Replace hash-external node config. This never edits manifest or edges.
    pub fn write_config(&self, id: &NodeId, config: &NodeConfig) -> Result<(), StoreError> {
        conlang_observability::trace_entry!("persistence::store", "write_config");
        require_node_dir(&self.node_dir(id))?;
        atomic_write(&self.node_dir(id).join("config"), &json_bytes(config)?)
    }

    /// Store an annotation under `annotation/`, rejecting absolute paths,
    /// `..`, prefixes and empty paths.
    pub fn write_annotation(
        &self,
        id: &NodeId,
        relative: impl AsRef<Path>,
        content: &[u8],
    ) -> Result<(), StoreError> {
        conlang_observability::trace_entry!("persistence::store", "write_annotation");
        let relative = checked_relative(relative.as_ref())?;
        let root = self.node_dir(id).join("annotation");
        require_directory(&root)?;
        let target = annotation_target(&root, relative, true)?;
        atomic_write(&target, content)
    }

    pub fn read_annotation(
        &self,
        id: &NodeId,
        relative: impl AsRef<Path>,
    ) -> Result<Vec<u8>, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "read_annotation");
        let relative = checked_relative(relative.as_ref())?;
        let root = self.node_dir(id).join("annotation");
        require_directory(&root)?;
        read_bytes(&annotation_target(&root, relative, false)?)
    }

    pub fn list_annotations(&self, id: &NodeId) -> Result<Vec<PathBuf>, StoreError> {
        conlang_observability::trace_entry!("persistence::store", "list_annotations");
        let root = self.node_dir(id).join("annotation");
        require_directory(&root)?;
        let mut files = Vec::new();
        collect_files(&root, &root, &mut files)?;
        files.sort();
        Ok(files)
    }

    fn validate_format(&self) -> Result<(), StoreError> {
        let path = self.root.join("format");
        let actual = read_bytes(&path)?;
        if actual != STORE_FORMAT.as_bytes() {
            return Err(StoreError::Format(format!(
                "unsupported store format in {}",
                path.display()
            )));
        }
        Ok(())
    }

    fn objects_dir(&self) -> PathBuf {
        self.root.join("objects")
    }

    fn nodes_dir(&self) -> PathBuf {
        self.root.join("nodes")
    }

    fn node_dir(&self, id: &NodeId) -> PathBuf {
        self.nodes_dir().join(id.as_str())
    }

    fn persist_snapshot(
        &self,
        document: &LanguageDocument,
        nativization: Nativization,
    ) -> Result<SnapshotManifest, StoreError> {
        let language = document.language();
        let mut globals = Language::new();
        globals.dsl_decls.clone_from(&language.dsl_decls);
        globals.distribution.clone_from(&language.distribution);
        let globals = self.put_object(globals.dump().as_bytes())?;

        let mut canonical_traits = language.traits.iter().collect::<Vec<_>>();
        canonical_traits.sort_by(|left, right| {
            (!left.global, left.name.as_str()).cmp(&(!right.global, right.name.as_str()))
        });
        let mut traits = Vec::with_capacity(canonical_traits.len());
        for trait_def in canonical_traits {
            let mut fragment = Language::new();
            fragment.traits.push(trait_def.clone());
            traits.push(NamedObject {
                name: trait_def.name.clone(),
                object: self.put_object(fragment.dump().as_bytes())?,
            });
        }

        let mut paradigms = Vec::with_capacity(language.paradigms.len());
        for paradigm in &language.paradigms {
            let mut fragment = Language::new();
            fragment.paradigms.push(paradigm.clone());
            paradigms.push(NamedObject {
                name: paradigm.name.clone(),
                object: self.put_object(fragment.dump().as_bytes())?,
            });
        }
        paradigms.sort_by(|left, right| left.name.cmp(&right.name));

        let mut signs = Vec::with_capacity(language.signs.len());
        for sign in &language.signs {
            let mut fragment = Language::new();
            fragment.signs.push(sign.clone());
            signs.push(NamedObject {
                name: sign.name.clone(),
                object: self.put_object(fragment.dump().as_bytes())?,
            });
        }
        signs.sort_by(|left, right| left.name.cmp(&right.name));

        let identities_source = document.manifest_json()?;
        let identities = self.put_object(identities_source.as_bytes())?;
        Ok(SnapshotManifest {
            schema: SNAPSHOT_SCHEMA.to_owned(),
            source_sha256: sha256_hex(document.source().as_bytes()),
            identity_sha256: sha256_hex(identities_source.as_bytes()),
            globals,
            traits,
            paradigms,
            signs,
            identities,
            nativization: nativization.into(),
        })
    }

    fn persist_edges(&self, edges: &[Edge]) -> Result<EdgeManifest, StoreError> {
        let mut stored = Vec::with_capacity(edges.len());
        for edge in edges {
            stored.push(StoredEdge {
                from: edge.from.as_str().to_owned(),
                changeset: edge
                    .changeset
                    .as_ref()
                    .map(|source| self.put_object(source.as_bytes()))
                    .transpose()?,
            });
        }
        Ok(EdgeManifest {
            schema: EDGES_SCHEMA.to_owned(),
            edges: stored,
        })
    }

    fn materialize_snapshot(
        &self,
        manifest: &SnapshotManifest,
    ) -> Result<LanguageDocument, StoreError> {
        let globals = String::from_utf8(self.get_object(&manifest.globals)?)
            .map_err(|error| StoreError::Format(error.to_string()))?;
        let mut sections = Vec::new();
        if !globals.is_empty() {
            sections.push(globals);
        }
        for item in &manifest.traits {
            let fragment = String::from_utf8(self.get_object(&item.object)?)
                .map_err(|error| StoreError::Format(error.to_string()))?;
            validate_named_fragment(&fragment, &item.name, NamedKind::Trait)?;
            sections.push(fragment);
        }
        for item in &manifest.paradigms {
            let fragment = String::from_utf8(self.get_object(&item.object)?)
                .map_err(|error| StoreError::Format(error.to_string()))?;
            validate_named_fragment(&fragment, &item.name, NamedKind::Paradigm)?;
            sections.push(fragment);
        }
        for item in &manifest.signs {
            let fragment = String::from_utf8(self.get_object(&item.object)?)
                .map_err(|error| StoreError::Format(error.to_string()))?;
            validate_named_fragment(&fragment, &item.name, NamedKind::Sign)?;
            sections.push(fragment);
        }
        let source = sections.join("\n");
        let canonical = Language::parse(&source)
            .map_err(|error| StoreError::Format(error.to_string()))?
            .dump();
        if canonical != source {
            return Err(StoreError::Format(
                "snapshot object order is not canonical".to_owned(),
            ));
        }
        let actual_source = sha256_hex(source.as_bytes());
        if actual_source != manifest.source_sha256 {
            return Err(StoreError::ObjectCorrupt {
                expected: manifest.source_sha256.clone(),
                actual: actual_source,
            });
        }
        let identities = String::from_utf8(self.get_object(&manifest.identities)?)
            .map_err(|error| StoreError::Format(error.to_string()))?;
        let actual_identity = sha256_hex(identities.as_bytes());
        if actual_identity != manifest.identity_sha256 {
            return Err(StoreError::ObjectCorrupt {
                expected: manifest.identity_sha256.clone(),
                actual: actual_identity,
            });
        }
        Ok(LanguageDocument::open(&source, &identities)?)
    }

    fn materialize_edges(&self, manifest: &EdgeManifest) -> Result<Vec<Edge>, StoreError> {
        let mut edges = Vec::with_capacity(manifest.edges.len());
        for edge in &manifest.edges {
            let from = NodeId::parse(edge.from.clone())?;
            let changeset = edge
                .changeset
                .as_ref()
                .map(|object| {
                    String::from_utf8(self.get_object(object)?)
                        .map_err(|error| StoreError::Format(error.to_string()))
                })
                .transpose()?;
            edges.push(Edge { from, changeset });
        }
        Ok(edges)
    }

    fn put_object(&self, content: &[u8]) -> Result<String, StoreError> {
        let hash = sha256_hex(content);
        let target = self.objects_dir().join(&hash);
        if target.exists() {
            let existing = read_bytes(&target)?;
            let actual = sha256_hex(&existing);
            if actual != hash || existing != content {
                return Err(StoreError::ObjectCorrupt {
                    expected: hash,
                    actual,
                });
            }
            return Ok(hash);
        }
        let temporary = self.objects_dir().join(format!(".{hash}.tmp"));
        if temporary.exists() {
            remove_file(&temporary)?;
        }
        write_new_file(&temporary, content)?;
        match fs::rename(&temporary, &target) {
            Ok(()) => Ok(hash),
            Err(_) if target.exists() => {
                remove_file(&temporary)?;
                let existing = read_bytes(&target)?;
                let actual = sha256_hex(&existing);
                if actual == hash && existing == content {
                    Ok(hash)
                } else {
                    Err(StoreError::ObjectCorrupt {
                        expected: hash,
                        actual,
                    })
                }
            }
            Err(source) => Err(StoreError::Io {
                path: target,
                source,
            }),
        }
    }

    fn get_object(&self, hash: &str) -> Result<Vec<u8>, StoreError> {
        validate_hash(hash)?;
        let content = read_bytes(&self.objects_dir().join(hash))?;
        let actual = sha256_hex(&content);
        if actual != hash {
            return Err(StoreError::ObjectCorrupt {
                expected: hash.to_owned(),
                actual,
            });
        }
        Ok(content)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SnapshotManifest {
    schema: String,
    source_sha256: String,
    identity_sha256: String,
    globals: String,
    traits: Vec<NamedObject>,
    #[serde(default)]
    paradigms: Vec<NamedObject>,
    signs: Vec<NamedObject>,
    identities: String,
    nativization: StoredNativization,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct NamedObject {
    name: String,
    object: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum StoredNativization {
    None,
    Pidgin,
    Creole { generation: u32 },
}

impl From<Nativization> for StoredNativization {
    fn from(value: Nativization) -> StoredNativization {
        match value {
            Nativization::None => StoredNativization::None,
            Nativization::Pidgin => StoredNativization::Pidgin,
            Nativization::Creole { generation } => StoredNativization::Creole { generation },
        }
    }
}

impl From<StoredNativization> for Nativization {
    fn from(value: StoredNativization) -> Nativization {
        match value {
            StoredNativization::None => Nativization::None,
            StoredNativization::Pidgin => Nativization::Pidgin,
            StoredNativization::Creole { generation } => Nativization::Creole { generation },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct EdgeManifest {
    schema: String,
    edges: Vec<StoredEdge>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredEdge {
    from: String,
    changeset: Option<String>,
}

#[derive(Debug, Clone, Copy)]
enum NamedKind {
    Trait,
    Paradigm,
    Sign,
}

fn validate_named_fragment(
    source: &str,
    expected: &str,
    kind: NamedKind,
) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::store", "validate_named_fragment");
    let parsed = Language::parse(source).map_err(|error| StoreError::Format(error.to_string()))?;
    let actual = match kind {
        NamedKind::Trait
            if parsed.traits.len() == 1
                && parsed.paradigms.is_empty()
                && parsed.signs.is_empty() =>
        {
            Some(parsed.traits[0].name.as_str())
        }
        NamedKind::Paradigm
            if parsed.paradigms.len() == 1
                && parsed.traits.is_empty()
                && parsed.signs.is_empty() =>
        {
            Some(parsed.paradigms[0].name.as_str())
        }
        NamedKind::Sign
            if parsed.signs.len() == 1
                && parsed.traits.is_empty()
                && parsed.paradigms.is_empty() =>
        {
            Some(parsed.signs[0].name.as_str())
        }
        _ => None,
    };
    if actual != Some(expected) {
        return Err(StoreError::Format(format!(
            "{kind:?} object is not the declared {expected:?}"
        )));
    }
    Ok(())
}

fn validate_hash(hash: &str) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::store", "validate_hash");
    if hash.len() == 64
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        Ok(())
    } else {
        Err(StoreError::Format(format!("invalid object hash {hash:?}")))
    }
}
