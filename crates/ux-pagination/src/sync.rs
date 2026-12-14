//! Locks on the lazily filled caches of a pagination result.
//!
//! Upstream: none

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Locks `mutex`. A cache holds values that are replaced whole, so a
/// panic cannot leave one half-written: a poisoned lock is still usable.
#[expect(
    clippy::disallowed_methods,
    reason = "the caches hold values replaced whole, so a poisoned lock holds a whole value"
)]
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
