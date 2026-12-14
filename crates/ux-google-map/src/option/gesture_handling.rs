//! Port of `Symfony\UX\Map\Bridge\Google\Option\GestureHandling`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-google-map src/Option/GestureHandling.php

use php_value::Value;
use symfony_ux_map::Error;

/// `GestureHandling::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Bridge\\Google\\Option\\GestureHandling";

/// `enum GestureHandling: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureHandling {
    /// `COOPERATIVE = 'cooperative'`.
    Cooperative,
    /// `GREEDY = 'greedy'`.
    Greedy,
    /// `NONE = 'none'`.
    None,
    /// `AUTO = 'auto'`.
    Auto,
}

impl GestureHandling {
    /// `GestureHandling::cases()`.
    pub const CASES: [Self; 4] = [Self::Cooperative, Self::Greedy, Self::None, Self::Auto];

    /// `->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Cooperative => "cooperative",
            Self::Greedy => "greedy",
            Self::None => "none",
            Self::Auto => "auto",
        }
    }

    /// `GestureHandling::from($value)`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` and `ValueError`.
    pub fn from_value(value: &Value) -> Result<Self, Error> {
        super::string_case(CLASS, &Self::CASES, Self::value, value)
    }
}
