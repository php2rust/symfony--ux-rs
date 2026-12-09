//! Port of `Symfony\UX\LiveComponent\Attribute\PostHydrate`: registers a `PostHydrate` hook.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Attribute/PostHydrate.php

/// `#[PostHydrate(priority: ...)]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PostHydrate {
    /// `$priority`: if multiple hooks are registered in a component,
    /// the order in which they are called (higher called earlier).
    pub priority: i64,
}

impl PostHydrate {
    /// `new PostHydrate($priority)`.
    #[must_use]
    pub const fn new(priority: i64) -> Self {
        Self { priority }
    }
}
