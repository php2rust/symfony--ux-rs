//! Port of `Symfony\UX\Map\Bridge\Google\Option\ControlPosition`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-google-map src/Option/ControlPosition.php

use php_value::Value;
use symfony_ux_map::Error;

/// `ControlPosition::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Bridge\\Google\\Option\\ControlPosition";

/// `enum ControlPosition: int`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlPosition {
    /// `BLOCK_END_INLINE_CENTER = 24`.
    BlockEndInlineCenter,
    /// `BLOCK_END_INLINE_END = 25`.
    BlockEndInlineEnd,
    /// `BLOCK_END_INLINE_START = 23`.
    BlockEndInlineStart,
    /// `BLOCK_START_INLINE_CENTER = 15`.
    BlockStartInlineCenter,
    /// `BLOCK_START_INLINE_END = 16`.
    BlockStartInlineEnd,
    /// `BLOCK_START_INLINE_START = 14`.
    BlockStartInlineStart,
    /// `INLINE_END_BLOCK_CENTER = 21`.
    InlineEndBlockCenter,
    /// `INLINE_END_BLOCK_END = 22`.
    InlineEndBlockEnd,
    /// `INLINE_END_BLOCK_START = 20`.
    InlineEndBlockStart,
    /// `INLINE_START_BLOCK_CENTER = 17`.
    InlineStartBlockCenter,
    /// `INLINE_START_BLOCK_END = 19`.
    InlineStartBlockEnd,
    /// `INLINE_START_BLOCK_START = 18`.
    InlineStartBlockStart,
}

impl ControlPosition {
    /// `ControlPosition::cases()`.
    pub const CASES: [Self; 12] = [
        Self::BlockEndInlineCenter,
        Self::BlockEndInlineEnd,
        Self::BlockEndInlineStart,
        Self::BlockStartInlineCenter,
        Self::BlockStartInlineEnd,
        Self::BlockStartInlineStart,
        Self::InlineEndBlockCenter,
        Self::InlineEndBlockEnd,
        Self::InlineEndBlockStart,
        Self::InlineStartBlockCenter,
        Self::InlineStartBlockEnd,
        Self::InlineStartBlockStart,
    ];

    /// `->value`.
    #[must_use]
    pub const fn value(self) -> i64 {
        match self {
            Self::BlockEndInlineCenter => 24,
            Self::BlockEndInlineEnd => 25,
            Self::BlockEndInlineStart => 23,
            Self::BlockStartInlineCenter => 15,
            Self::BlockStartInlineEnd => 16,
            Self::BlockStartInlineStart => 14,
            Self::InlineEndBlockCenter => 21,
            Self::InlineEndBlockEnd => 22,
            Self::InlineEndBlockStart => 20,
            Self::InlineStartBlockCenter => 17,
            Self::InlineStartBlockEnd => 19,
            Self::InlineStartBlockStart => 18,
        }
    }

    /// `ControlPosition::from($value)`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` and `ValueError`.
    pub fn from_value(value: &Value) -> Result<Self, Error> {
        super::int_case(CLASS, &Self::CASES, Self::value, value)
    }
}
