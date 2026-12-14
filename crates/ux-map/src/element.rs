//! Port of the `Symfony\UX\Map\Element` interface: what a map draws
//! (a marker, a polygon, a polyline, a circle, a rectangle).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Element.php

use std::fmt::Debug;

use php_value::{PhpArray, PhpString};

/// `interface Element`, with the `$id` property and `toArray()` that
/// every element has.
pub trait Element: Debug + Send + Sync {
    /// `$element->id`.
    fn id(&self) -> Option<&PhpString>;

    /// `toArray()`.
    fn to_array(&self) -> PhpArray;
}
