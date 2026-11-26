//! Host-owned logging. Libraries emit `tracing` events but never install a subscriber.
//!
//! In PowerShell, `$env:CONLANG_LOG='app::preview=debug,language::system=debug'`
//! enables just those targets (and their descendants). Unset it to restore silence.
//! Business results and linguistic traces never contain these diagnostic events.
#![forbid(unsafe_code)]

#[cfg(feature = "host")]
mod config;
#[cfg(feature = "host")]
mod request;

#[cfg(feature = "host")]
pub use config::{init_from_env, subscriber};
#[cfg(feature = "host")]
pub use request::{next_trace_id, request_span};

#[doc(hidden)]
pub use tracing;

/// Emit a module entry without wrapping a result or retaining a guard on deep
/// interpreter frames. Request correlation comes from the host's current span.
/// Enable one module with `CONLANG_LOG=target=debug`.
#[macro_export]
macro_rules! trace_entry {
    ($target:literal, $operation:literal) => {{
        // Event construction is kept out of the business function's stack frame.
        #[inline(never)]
        fn emit() {
            $crate::tracing::debug!(target: $target, operation = $operation, event = "entry");
        }
        emit();
    }};
}
