//! The `Symfony\UX\Map\Distance` namespace: distances between points.
//!
//! Upstream: none

pub mod distance_calculator;
pub mod distance_calculator_interface;
pub mod distance_unit;
pub mod haversine_distance_calculator;
pub mod spherical_cosine_distance_calculator;
pub mod vincenty_distance_calculator;

use std::f64::consts::PI;

pub use distance_calculator::DistanceCalculator;
pub use distance_calculator_interface::DistanceCalculatorInterface;
pub use distance_unit::DistanceUnit;
pub use haversine_distance_calculator::HaversineDistanceCalculator;
pub use spherical_cosine_distance_calculator::SphericalCosineDistanceCalculator;
pub use vincenty_distance_calculator::VincentyDistanceCalculator;

/// PHP's `deg2rad()`: `$number / 180 * M_PI`.
pub(crate) fn deg2rad(number: f64) -> f64 {
    number / 180.0 * PI
}
