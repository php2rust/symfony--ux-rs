//! Locks on the lazily filled caches of a pagination result and on
//! the registries.
//!
//! Upstream: none

use std::sync::{Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// Locks `mutex`. A cache holds values that are replaced whole, so a
/// panic cannot leave one half-written: a poisoned lock is still usable.
#[expect(
    clippy::disallowed_methods,
    reason = "the caches hold values replaced whole, so a poisoned lock holds a whole value"
)]
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Reads `lock`; a registry holds values pushed whole.
#[expect(
    clippy::disallowed_methods,
    reason = "a registry holds values pushed whole, so a poisoned lock holds whole values"
)]
pub fn read<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(PoisonError::into_inner)
}

/// Writes `lock`; a registry holds values pushed whole.
#[expect(
    clippy::disallowed_methods,
    reason = "a registry holds values pushed whole, so a poisoned lock holds whole values"
)]
pub fn write<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(PoisonError::into_inner)
}
