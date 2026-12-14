//! Port of `Symfony\UX\Translator\Intl\Location`: where a node of a
//! message starts and ends.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/Intl/Location.php

use crate::intl::position::Position;

/// `final class Location`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    /// `$start`.
    pub start: Position,
    /// `$end`.
    pub end: Position,
}

impl Location {
    /// `new Location($start, $end)`.
    #[must_use]
    pub const fn new(start: Position, end: Position) -> Self {
        Self { start, end }
    }
}
