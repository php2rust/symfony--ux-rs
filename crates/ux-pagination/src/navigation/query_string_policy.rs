//! Port of `Symfony\UX\Pagination\Navigation\QueryStringPolicy`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Navigation/QueryStringPolicy.php

/// `enum QueryStringPolicy`: whether the current request's query string
/// is kept in the page URLs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum QueryStringPolicy {
    /// `Preserve`.
    #[default]
    Preserve,
    /// `Discard`.
    Discard,
}
