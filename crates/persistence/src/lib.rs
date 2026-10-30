//! Host persistence for evolution graphs (P60/P64).
//!
//! The semantic crates remain filesystem-free. This crate owns the host
//! boundary:
//!
//! - canonical top-level language fragments and changesets live in a shared,
//!   content-addressed `objects/` directory (P60);
//! - every evolution node has `nodes/<id>/{manifest,edges,annotation/,config}`
//!   (P64);
//! - snapshot, edges and nativization are hash-in; annotation, config and
//!   labels are hash-out;
//! - loading always revalidates object hashes, exact source/identity pairing,
//!   node-v2 ids and replay/fsck before returning an
//!   [`EvolutionGraph`](conlang_changeset::evolution::EvolutionGraph).

// Unsafe code is denied crate-wide and allowed only inside the minimal
// Windows `ReplaceFileW` wrapper in filesystem.rs. `windows-sys` exposes raw FFI, while
// the public persistence API remains safe.
#![deny(unsafe_code)]
#![deny(missing_debug_implementations)]

mod error;
mod filesystem;
mod packages;
mod project;
mod store;
pub use error::StoreError;
pub use project::{
    LockedPackage, NodeConfig, PackagesLock, ProjectDocument, ProjectPackages, ViewDocument,
    PACKAGES_LOCK_SCHEMA,
};

pub use store::GraphStore;
