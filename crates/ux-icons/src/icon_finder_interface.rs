//! Port of `Symfony\UX\Icons\IconFinderInterface`: the names of the
//! icons an application uses.
//!
//! Upstream: symfony/ux-icons src/IconFinderInterface.php

use crate::exception::Error;

/// The names of `icons()`, as PHP's generators give them: a finder may
/// fail after it has given some names, so each item is a result.
pub type IconNames<'a> = Box<dyn Iterator<Item = Result<String, Error>> + 'a>;

/// `IconFinderInterface`.
pub trait IconFinderInterface: Send + Sync {
    /// `icons()`: names are either prefixed (`lucide:circle`) or, for
    /// icons stored in the local icon directory, bare (`circle`).
    fn icons(&self) -> IconNames<'_>;
}
