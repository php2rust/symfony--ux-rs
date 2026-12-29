//! Port of `Symfony\UX\Css\Engine\StyleEntry` (internal): one atomic
//! style, as Panda's encoder hashes it: the value is kept as the string
//! JavaScript would print.
//!
//! Upstream's `hash()` only tells entries apart, which `Hash` and `Eq` do
//! here.
//!
//! Upstream: symfony/ux-css src/Engine/StyleEntry.php

/// `StyleEntry`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StyleEntry {
    /// `$property`.
    pub property: String,
    /// `$value`.
    pub value: String,
    /// `$conditions`.
    pub conditions: Vec<String>,
}
