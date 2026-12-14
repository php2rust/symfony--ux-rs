//! Port of `Symfony\UX\Map\Distance\SphericalCosineDistanceCalculator`:
//! the spherical law of cosines.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Distance/SphericalCosineDistanceCalculator.php

#![expect(
    clippy::suboptimal_flops,
    reason = "PHP computes a * b + c with two roundings; mul_add and powi would change results"
)]

use crate::distance::deg2rad;
use crate::distance::distance_calculator_interface::DistanceCalculatorInterface;
use crate::error::Error;
use crate::point::Point;

/// `EARTH_RADIUS`, in meters.
const EARTH_RADIUS: f64 = 6_371_000.0;

/// `final class SphericalCosineDistanceCalculator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SphericalCosineDistanceCalculator;

impl DistanceCalculatorInterface for SphericalCosineDistanceCalculator {
    fn calculate_distance(&self, point1: &Point, point2: &Point) -> Result<f64, Error> {
        let lat1_rad = deg2rad(point1.get_latitude());
        let lat2_rad = deg2rad(point2.get_latitude());
        let lng1_rad = deg2rad(point1.get_longitude());
        let lng2_rad = deg2rad(point2.get_longitude());

        let cos_distance = lat1_rad.sin() * lat2_rad.sin()
            + lat1_rad.cos() * lat2_rad.cos() * (lng2_rad - lng1_rad).cos();

        // Correct for floating-point errors.
        #[expect(
            clippy::manual_clamp,
            reason = "PHP's min(1.0, max(-1.0, NAN)) gives -1.0, as max/min do; clamp keeps NAN"
        )]
        let cos_distance = cos_distance.max(-1.0).min(1.0);

        let angle = cos_distance.acos();

        Ok(EARTH_RADIUS * angle)
    }
}
