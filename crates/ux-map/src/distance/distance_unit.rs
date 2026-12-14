//! Port of `Symfony\UX\Map\Distance\DistanceUnit`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Distance/DistanceUnit.php

/// `enum DistanceUnit: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistanceUnit {
    /// `Meter = 'm'`.
    Meter,
    /// `Kilometer = 'km'`.
    Kilometer,
    /// `Mile = 'mi'`.
    Mile,
    /// `NauticalMile = 'nmi'`.
    NauticalMile,
}

impl DistanceUnit {
    /// `DistanceUnit::cases()`.
    pub const CASES: [Self; 4] = [Self::Meter, Self::Kilometer, Self::Mile, Self::NauticalMile];

    /// `->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Meter => "m",
            Self::Kilometer => "km",
            Self::Mile => "mi",
            Self::NauticalMile => "nmi",
        }
    }

    /// `getConversionFactor()`: the unit's length in meters, inverted.
    #[must_use]
    pub const fn get_conversion_factor(self) -> f64 {
        match self {
            Self::Meter => 1.0,
            Self::Kilometer => 0.001,
            Self::Mile => 0.000_621_371,
            Self::NauticalMile => 0.000_539_957,
        }
    }

    /// `getConversionFactorTo($unit)`.
    #[must_use]
    pub fn get_conversion_factor_to(self, unit: Self) -> f64 {
        self.get_conversion_factor() / unit.get_conversion_factor()
    }

    /// `getConversionFactorFrom($unit)`.
    #[must_use]
    pub fn get_conversion_factor_from(self, unit: Self) -> f64 {
        unit.get_conversion_factor() / self.get_conversion_factor()
    }
}
