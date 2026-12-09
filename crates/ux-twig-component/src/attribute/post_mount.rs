//! Port of `Symfony\UX\TwigComponent\Attribute\PostMount`: a hook called
//! after the data is mounted.
//!
//! Upstream: symfony/ux-twig-component src/Attribute/PostMount.php

/// `#[PostMount(priority: ...)]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PostMount {
    /// If multiple hooks are registered in a component, use to configure
    /// the order in which they are called (higher called earlier).
    pub priority: i64,
}
