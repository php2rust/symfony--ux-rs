//! Port of the `Symfony\UX\Map\MapOptionsInterface` interface: the
//! options of a map that are proper to one provider (Google, Leaflet).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/MapOptionsInterface.php

#![expect(
    clippy::disallowed_types,
    reason = "options are an object that the map and the caller share (Arc), as PHP shares objects"
)]

use std::fmt::Debug;
use std::sync::Arc;

use php_value::PhpArray;

use crate::error::Error;

/// `interface MapOptionsInterface`.
pub trait MapOptionsInterface: Debug + Send + Sync {
    /// `$options::class`.
    fn class(&self) -> &str;

    /// `toArray()`.
    fn to_array(&self) -> PhpArray;
}

/// `static fromArray(array $array): self` of an options class.
pub type FromArray = fn(&PhpArray) -> Result<Arc<dyn MapOptionsInterface>, Error>;

/// `assertEquals()` of two options objects: the same class and the same
/// properties (their arrays).
#[must_use]
pub fn equals(a: &dyn MapOptionsInterface, b: &dyn MapOptionsInterface) -> bool {
    a.class() == b.class() && a.to_array() == b.to_array()
}
