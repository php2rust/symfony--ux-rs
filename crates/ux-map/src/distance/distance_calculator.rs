//! Port of `Symfony\UX\Map\Distance\DistanceCalculator`: a calculator's
//! distance, in a unit.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Distance/DistanceCalculator.php

use crate::distance::distance_calculator_interface::DistanceCalculatorInterface;
use crate::distance::distance_unit::DistanceUnit;
use crate::distance::vincenty_distance_calculator::VincentyDistanceCalculator;
use crate::error::Error;
use crate::point::Point;

/// `final class DistanceCalculator implements DistanceCalculatorInterface`.
#[derive(Debug)]
pub struct DistanceCalculator {
    calculator: Box<dyn DistanceCalculatorInterface>,
    unit: DistanceUnit,
}

impl Default for DistanceCalculator {
    /// `new DistanceCalculator()`: Vincenty's formula, in meters.
    fn default() -> Self {
        Self::new(Box::new(VincentyDistanceCalculator), DistanceUnit::Meter)
    }
}

impl DistanceCalculator {
    /// `new DistanceCalculator($calculator, $unit)`.
    #[must_use]
    pub fn new(calculator: Box<dyn DistanceCalculatorInterface>, unit: DistanceUnit) -> Self {
        Self { calculator, unit }
    }
}

impl DistanceCalculatorInterface for DistanceCalculator {
    fn calculate_distance(&self, point1: &Point, point2: &Point) -> Result<f64, Error> {
        Ok(self.calculator.calculate_distance(point1, point2)? * self.unit.get_conversion_factor())
    }
}
