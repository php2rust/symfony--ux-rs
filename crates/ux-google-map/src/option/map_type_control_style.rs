//! Port of `Symfony\UX\Map\Bridge\Google\Option\MapTypeControlStyle`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-google-map src/Option/MapTypeControlStyle.php

use php_value::Value;
use symfony_ux_map::Error;

/// `MapTypeControlStyle::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Bridge\\Google\\Option\\MapTypeControlStyle";

/// `enum MapTypeControlStyle: int`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapTypeControlStyle {
    /// `DEFAULT = 0`.
    Default,
    /// `DROPDOWN_MENU = 2`.
    DropdownMenu,
    /// `HORIZONTAL_BAR = 1`.
    HorizontalBar,
}

impl MapTypeControlStyle {
    /// `MapTypeControlStyle::cases()`.
    pub const CASES: [Self; 3] = [Self::Default, Self::DropdownMenu, Self::HorizontalBar];

    /// `->value`.
    #[must_use]
    pub const fn value(self) -> i64 {
        match self {
            Self::Default => 0,
            Self::DropdownMenu => 2,
            Self::HorizontalBar => 1,
        }
    }

    /// `MapTypeControlStyle::from($value)`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` and `ValueError`.
    pub fn from_value(value: &Value) -> Result<Self, Error> {
        super::int_case(CLASS, &Self::CASES, Self::value, value)
    }
}
