//! The `Symfony\UX\Map\Cluster` namespace: points grouped by place.
//!
//! Upstream: none

#[expect(clippy::module_inception, reason = "the port of Cluster/Cluster.php")]
pub mod cluster;
pub mod clustering_algorithm_interface;
pub mod grid_clustering_algorithm;
pub mod morton_clustering_algorithm;

pub use cluster::Cluster;
pub use clustering_algorithm_interface::ClusteringAlgorithmInterface;
pub use grid_clustering_algorithm::GridClusteringAlgorithm;
pub use morton_clustering_algorithm::MortonClusteringAlgorithm;

use crate::error::Error;

/// PHP's `$a << $b` on ints.
pub(crate) fn shl(a: i64, b: i64) -> Result<i64, Error> {
    if b < 0 {
        return Err(Error::new(
            "ArithmeticError",
            "Bit shift by negative number",
        ));
    }
    Ok(u32::try_from(b)
        .ok()
        .filter(|b| *b < 64)
        .map_or(0, |b| a.wrapping_shl(b)))
}
