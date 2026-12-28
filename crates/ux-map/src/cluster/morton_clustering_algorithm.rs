//! Port of `Symfony\UX\Map\Cluster\MortonClusteringAlgorithm`: one
//! cluster per Morton code (Z-order curve) of the points' cells.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Cluster/MortonClusteringAlgorithm.php

use std::collections::HashMap;

use php_value::numeric::float_to_int;

use crate::cluster::cluster::Cluster;
use crate::cluster::clustering_algorithm_interface::ClusteringAlgorithmInterface;
use crate::cluster::shl;
use crate::error::Error;
use crate::point::Point;

/// `final class MortonClusteringAlgorithm`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MortonClusteringAlgorithm;

/// The low 32 bits of `v` spread to the even positions.
const fn spread(mut v: i64) -> i64 {
    v = (v | (v << 16)) & 0x0000_ffff_0000_ffff;
    v = (v | (v << 8)) & 0x00ff_00ff_00ff_00ff;
    v = (v | (v << 4)) & 0x0f0f_0f0f_0f0f_0f0f;
    v = (v | (v << 2)) & 0x3333_3333_3333_3333;
    v = (v | (v << 1)) & 0x5555_5555_5555_5555;
    v
}

impl ClusteringAlgorithmInterface for MortonClusteringAlgorithm {
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP's int to float multiplication"
    )]
    fn cluster(&self, points: &[Point], zoom: f64) -> Result<Vec<Cluster>, Error> {
        let resolution = shl(1, float_to_int(zoom))?;
        // `$clustersMap[$code]`, in the order the codes were first set.
        let mut clusters_map: Vec<Cluster> = Vec::new();
        let mut index: HashMap<i64, usize> = HashMap::new();

        for point in points {
            let x_norm = (point.get_longitude() + 180.0) / 360.0;
            let y_norm = (point.get_latitude() + 90.0) / 180.0;

            let x = spread(float_to_int((x_norm * resolution as f64).floor()));
            let y = spread(float_to_int((y_norm * resolution as f64).floor()));

            let code = (y << 1) | x;

            if let Some(cluster) = index.get(&code).and_then(|i| clusters_map.get_mut(*i)) {
                cluster.add_point(*point);
            } else {
                index.insert(code, clusters_map.len());
                clusters_map.push(Cluster::new(*point));
            }
        }

        Ok(clusters_map)
    }
}
