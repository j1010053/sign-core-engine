//! Shared structural comparisons for typed feature-bundle selectors.
//!
//! This module does not read Sign values or decide how missing features behave.
//! Those runtime policies are still distinct from static branch coverage.

/// Whether every bundle matched by `current` would already match `earlier`.
pub(super) fn pattern_covers(earlier: &[Option<String>], current: &[Option<String>]) -> bool {
    earlier.len() == current.len()
        && earlier
            .iter()
            .zip(current)
            .all(|(earlier, current)| earlier.is_none() || earlier == current)
}
