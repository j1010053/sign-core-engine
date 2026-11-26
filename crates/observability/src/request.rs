//! Correlation is host metadata, unrelated to source identity, replay, or RNG seeds.

use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_REQUEST: AtomicU64 = AtomicU64::new(1);

pub fn next_trace_id() -> String {
    format!(
        "{:08x}-{:016x}",
        std::process::id(),
        NEXT_REQUEST.fetch_add(1, Ordering::Relaxed)
    )
}

/// Hold this span only over synchronous work. Async hosts use `#[instrument]`
/// with `trace_id = next_trace_id()` so context follows each future's polling.
pub fn request_span(entry_point: &'static str) -> tracing::Span {
    tracing::info_span!(
        target: "conlang_request",
        "request",
        trace_id = next_trace_id(),
        entry_point
    )
}
