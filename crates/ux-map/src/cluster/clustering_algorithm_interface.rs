//! Port of the `Symfony\UX\Map\Cluster\ClusteringAlgorithmInterface`
//! interface.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Cluster/ClusteringAlgorithmInterface.php

use crate::cluster::cluster::Cluster;
use crate::error::Error;
use crate::point::Point;

/// `interface ClusteringAlgorithmInterface`.
pub trait ClusteringAlgorithmInterface {
    /// `cluster($points, $zoom)`.
    ///
    /// # Errors
    ///
    /// PHP's errors for a zoom it cannot shift by.
    fn cluster(&self, points: &[Point], zoom: f64) -> Result<Vec<Cluster>, Error>;
}
