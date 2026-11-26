//! Persistence errors; public variants and messages are stable.
//! Data contracts only; diagnostics are emitted by the consuming service.

use conlang_changeset::evolution::EvolutionError;
use conlang_language::LibraryLoadError;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("PERSISTENCE_IO: {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("PERSISTENCE_FORMAT: {0}")]
    Format(String),
    #[error("PERSISTENCE_OBJECT_CORRUPT: expected {expected}, got {actual}")]
    ObjectCorrupt { expected: String, actual: String },
    #[error("PERSISTENCE_NODE_IMMUTABLE: {node} already stores different {field}")]
    ImmutableNode { node: String, field: &'static str },
    /// store 裡有這個節點,但傳進 `save` 的圖沒有它。
    ///
    /// `save` 是 append-only,**不替呼叫端刪東西**——若它會,一個只持有部分圖的
    /// 呼叫端就能不可逆地清空 store。但也不能默默忽略:那會讓「從圖裡移除節點
    /// → `save`」看起來成功,而下一次 `load` 又把它讀回來。故硬擋,並指向
    /// [`GraphStore::remove_node`]。
    #[error(
        "PERSISTENCE_STALE_NODE: {node} exists in the store but not in the graph; \
         call remove_node to delete it explicitly"
    )]
    StaleNode { node: String },
    /// 節點被 store 裡別的節點引用為 parent,不得移除(同 `EvolutionGraph` 側)。
    #[error("PERSISTENCE_NODE_HAS_DEPENDENTS: {node} is a parent of {dependent}")]
    NodeHasDependents { node: String, dependent: String },
    #[error("PERSISTENCE_PACKAGE_ID_INVALID: {0:?} is not a <namespace>:<name> package id")]
    InvalidPackageId(String),
    #[error("PERSISTENCE_PACKAGE_REQUIREMENT_INVALID: {0:?}")]
    InvalidPackageRequirement(String),
    #[error(
        "PERSISTENCE_PACKAGE_PATH_INVALID: {manifest}: {field} path {path:?} must be relative and traversal-free"
    )]
    InvalidPackagePath {
        manifest: PathBuf,
        field: &'static str,
        path: String,
    },
    #[error("PERSISTENCE_PACKAGE_UTF8: package file {0} is not UTF-8")]
    PackageFileNotUtf8(PathBuf),
    #[error(
        "PERSISTENCE_PACKAGE_LOCK_MISMATCH: {package} field {field} expected {expected:?}, got {actual:?}"
    )]
    PackageLockMismatch {
        package: String,
        field: &'static str,
        expected: String,
        actual: String,
    },
    #[error("PERSISTENCE_PROJECT_FORMAT: project.toml: {0}")]
    ProjectFormat(String),
    #[error("PERSISTENCE_VIEW_NAME_INVALID: {0:?} must be a single path segment")]
    InvalidViewName(String),
    #[error("PERSISTENCE_PATH_INVALID: annotation path {0:?} is not relative and traversal-free")]
    InvalidAnnotationPath(PathBuf),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Identity(#[from] conlang_language::IdentityError),
    #[error(transparent)]
    Evolution(#[from] EvolutionError),
    #[error(transparent)]
    PackageLoad(#[from] LibraryLoadError),
}
