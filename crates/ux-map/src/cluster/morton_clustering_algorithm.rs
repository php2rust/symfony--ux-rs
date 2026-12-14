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

/// The bits of `v` (16 of them) spread to the even positions.
fn spread(v: i64) -> Result<i64, Error> {
    let mut v = v & 0xffff;
    v = (v | shl(v, 8)?) & 0x00ff_00ff;
    v = (v | shl(v, 4)?) & 0x0f0f_0f0f;
    v = (v | shl(v, 2)?) & 0x3333_3333;
    v = (v | shl(v, 1)?) & 0x5555_5555;
    Ok(v)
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
            let x_norm = (point.get_latitude() + 180.0) / 360.0;
            let y_norm = (point.get_longitude() + 90.0) / 180.0;

            let x = spread(float_to_int((x_norm * resolution as f64).floor()))?;
            let y = spread(float_to_int((y_norm * resolution as f64).floor()))?;

            let code = shl(y, 1)? | x;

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
