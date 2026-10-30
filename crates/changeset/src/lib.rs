//! Step 13 primitive source edits.
//!
//! This crate depends on the synchronic language model, never the reverse.
//! It edits only a caller-owned [`LanguageDocument`]; compiled/effective
//! language state and runtime derived tokens are deliberately absent here.
//!
//! ```
//! use conlang_changeset::Anchor;
//! assert_ne!(Anchor::Start, Anchor::End);
//! ```

#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

mod function_model;
use conlang_language::LanguageDocument;

mod call;
pub mod diff;
mod edit;
pub mod evolution;
mod format;
pub mod function;
pub mod merge;
pub mod reconcile;
pub mod reconstruct;
pub mod rewrite;
pub mod state;
use edit::access::{
    application_at, case_at, case_branch_at, def_dimension, item_at_address, item_group,
};
use edit::model::item_kind;
pub use edit::model::{
    Anchor, DetachedNode, EditError, EditOutcome, LanguageDiff, LanguageDiffEntry, NodeSnapshot,
    NodeUpdate, PrimitiveEdit, PrimitiveKind, PrimitiveRecord, RecordDiagnostic,
};
use edit::snapshot::debug_value;
pub use edit::snapshot::source_node_snapshots;
pub use edit::{apply_edit, apply_edit_with_packages};
use edit::{apply_structural, detached_at};
use format::address::resolve_selector;
pub use format::codec::stable_node_selector;
use format::codec::{render_case_branch_block, render_item_block};
pub use format::interpreter::{ChangeInterpreter, ChangeSession};
pub use format::locks::{
    __lock_content_for_tests, change_set_prelude, change_set_prelude_with_packages,
    identity_manifest_digest, library_lock_digest, library_lock_digest_with_packages,
};
pub use format::model::{
    Adoption, DonorRef, DonorSpec, DumpError, LibraryLock, ReplayError, ReplayOutcome,
    ResolvedCall, ResolvedChangeSet, ResolvedStatement, StatementRecord, UnresolvedChangeSet,
    UnresolvedStatement, CHANGESET_SCHEMA_V1,
};
use format::statement::{apply_statement_structural, apply_statement_structural_with_packages};
use format::syntax::{parse_call_head, parse_selector, split_named_argument};
