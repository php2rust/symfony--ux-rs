//! Port of `Symfony\UX\Map\Distance\HaversineDistanceCalculator`: the
//! haversine formula, on a sphere.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Distance/HaversineDistanceCalculator.php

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

/// `final class HaversineDistanceCalculator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct HaversineDistanceCalculator;

impl DistanceCalculatorInterface for HaversineDistanceCalculator {
    fn calculate_distance(&self, point1: &Point, point2: &Point) -> Result<f64, Error> {
        let lat1_rad = deg2rad(point1.get_latitude());
        let lat2_rad = deg2rad(point2.get_latitude());
        let delta_lat = deg2rad(point2.get_latitude() - point1.get_latitude());
        let delta_lng = deg2rad(point2.get_longitude() - point1.get_longitude());

        let a = (delta_lat / 2.0).sin().powf(2.0)
            + lat1_rad.cos() * lat2_rad.cos() * (delta_lng / 2.0).sin().powf(2.0);
        let c = 2.0 * a.sqrt().min(1.0).asin();

        Ok(EARTH_RADIUS * c)
    }
}
