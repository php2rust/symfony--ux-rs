//! Port of `Symfony\UX\TwigComponent\ComponentStack`: the components
//! that are being rendered, the current one last.
//!
//! The renderer pushes and pops while the templates of the components
//! read the stack, so the list is behind a [`Mutex`] and the methods
//! take `&self`. The stack is one service in PHP, which the renderer and
//! other services (ux-live-component's subscribers) share: a clone of a
//! `ComponentStack` is the same stack.
//!
//! Upstream: symfony/ux-twig-component src/ComponentStack.php

#[expect(
    clippy::disallowed_types,
    reason = "the stack is one service that the renderer and the live subscribers share, as PHP shares it"
)]
use std::sync::Arc;
use std::sync::{Mutex, MutexGuard};

use php_value::Value;
use twig::Error;

use crate::mounted_component::MountedComponentHandle;

/// `ComponentStack`; a clone is the same stack.
#[derive(Debug, Default, Clone)]
pub struct ComponentStack {
    #[expect(
        clippy::disallowed_types,
        reason = "the stack is one service that the renderer and the live subscribers share, as PHP shares it"
    )]
    components: Arc<Mutex<Vec<MountedComponentHandle>>>,
}

/// The error for a lock that a panic left poisoned.
fn poisoned() -> Error {
    Error::exception("Error", "The ComponentStack state is not available")
}

impl ComponentStack {
    /// `new ComponentStack()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn components(&self) -> Result<MutexGuard<'_, Vec<MountedComponentHandle>>, Error> {
        self.components.lock().map_err(|_| poisoned())
    }

    /// `push($component)`.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn push(&self, component: MountedComponentHandle) -> Result<(), Error> {
        self.components()?.push(component);
        Ok(())
    }

    /// `pop()`: the current component, removed; `None` when the stack is
    /// empty.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn pop(&self) -> Result<Option<MountedComponentHandle>, Error> {
        Ok(self.components()?.pop())
    }

    /// `getCurrentComponent()`: the current component being rendered.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn current_component(&self) -> Result<Option<MountedComponentHandle>, Error> {
        Ok(self.components()?.last().cloned())
    }

    /// The first component that `getIterator()` gives last: the top-level
    /// component being rendered, `None` when the stack is empty.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn root_component(&self) -> Result<Option<MountedComponentHandle>, Error> {
        Ok(self.components()?.first().cloned())
    }

    /// `getParentComponent()`: the parent of the current component being
    /// rendered.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn parent_component(&self) -> Result<Option<MountedComponentHandle>, Error> {
        let components = self.components()?;
        Ok(components
            .len()
            .checked_sub(2)
            .and_then(|i| components.get(i).cloned()))
    }

    /// `hasParentComponent()`.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn has_parent_component(&self) -> Result<bool, Error> {
        Ok(self.parent_component()?.is_some())
    }

    /// `getProvidedByAncestor($key, $default)`: the value the closest
    /// ancestor of the current component provided for the given key.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn provided_by_ancestor(&self, key: &[u8], default: Value) -> Result<Value, Error> {
        // a copy, so that the lock is not held while a component is read
        for mounted in self.components_from_current()?.into_iter().skip(1) {
            if mounted.has_provided(key)? {
                return mounted.provided(key);
            }
        }

        Ok(default)
    }

    /// `reset()`: removes all components.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn reset(&self) -> Result<(), Error> {
        self.components()?.clear();
        Ok(())
    }

    /// `getIterator()`: the components, the current one first.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn components_from_current(&self) -> Result<Vec<MountedComponentHandle>, Error> {
        Ok(self.components()?.iter().rev().cloned().collect())
    }
}
