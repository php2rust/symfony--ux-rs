//! Port of `Symfony\UX\TwigComponent\Attribute\PreMount`: a hook called
//! before the data is mounted.
//!
//! Upstream: symfony/ux-twig-component src/Attribute/PreMount.php

/// `#[PreMount(priority: ...)]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PreMount {
    /// If multiple hooks are registered in a component, use to configure
    /// the order in which they are called (higher called earlier).
    pub priority: i64,
}
