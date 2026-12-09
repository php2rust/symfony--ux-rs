//! Port of `Symfony\UX\LiveComponent\Attribute\PreReRender`: registers a `PreReRender` hook.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Attribute/PreReRender.php

/// `#[PreReRender(priority: ...)]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PreReRender {
    /// `$priority`: if multiple hooks are registered in a component,
    /// the order in which they are called (higher called earlier).
    pub priority: i64,
}

impl PreReRender {
    /// `new PreReRender($priority)`.
    #[must_use]
    pub const fn new(priority: i64) -> Self {
        Self { priority }
    }
}
