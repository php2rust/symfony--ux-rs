//! Port of `Symfony\UX\LiveComponent\Attribute\PreDehydrate`: registers a `PreDehydrate` hook.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Attribute/PreDehydrate.php

/// `#[PreDehydrate(priority: ...)]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PreDehydrate {
    /// `$priority`: if multiple hooks are registered in a component,
    /// the order in which they are called (higher called earlier).
    pub priority: i64,
}

impl PreDehydrate {
    /// `new PreDehydrate($priority)`.
    #[must_use]
    pub const fn new(priority: i64) -> Self {
        Self { priority }
    }
}
