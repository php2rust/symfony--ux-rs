//! Port of the `Symfony\UX\Map\Distance\DistanceCalculatorInterface`
//! interface.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Distance/DistanceCalculatorInterface.php

use std::fmt::Debug;

use crate::error::Error;
use crate::point::Point;

/// `interface DistanceCalculatorInterface`.
pub trait DistanceCalculatorInterface: Debug + Send + Sync {
    /// `calculateDistance($point1, $point2)`, in meters.
    ///
    /// # Errors
    ///
    /// What a calculator throws (Vincenty's formula that does not
    /// converge).
    fn calculate_distance(&self, point1: &Point, point2: &Point) -> Result<f64, Error>;
}
