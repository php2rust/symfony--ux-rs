//! Port of `Symfony\UX\Map\Cluster\GridClusteringAlgorithm`: one cluster
//! per cell of a grid whose size follows the zoom.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Cluster/GridClusteringAlgorithm.php

use std::collections::HashMap;

use php_value::numeric::float_to_int;
use php_value::{Value, ops};

use crate::cluster::cluster::Cluster;
use crate::cluster::clustering_algorithm_interface::ClusteringAlgorithmInterface;
use crate::cluster::shl;
use crate::error::Error;
use crate::point::Point;

/// `final class GridClusteringAlgorithm`.
#[derive(Debug, Clone, Copy, Default)]
pub struct GridClusteringAlgorithm;

impl ClusteringAlgorithmInterface for GridClusteringAlgorithm {
    fn cluster(&self, points: &[Point], zoom: f64) -> Result<Vec<Cluster>, Error> {
        let grid_resolution = shl(1, float_to_int(zoom))?;
        let grid_size = ops::div(&Value::Int(360), &Value::Int(grid_resolution))?;
        let inv_grid_size = ops::to_float(&ops::div(&Value::Int(1), &grid_size)?);

        let row_size = grid_resolution.wrapping_add(1);

        // `$cells[$key]`, in the order the keys were first set.
        let mut cells: Vec<Cluster> = Vec::new();
        let mut index: HashMap<i64, usize> = HashMap::new();

        for point in points {
            let lng = point.get_longitude();
            let lat = point.get_latitude();

            let grid_x = float_to_int((lng + 180.0) * inv_grid_size);
            let grid_y = float_to_int((lat + 90.0) * inv_grid_size);

            let key = grid_y.wrapping_mul(row_size).wrapping_add(grid_x);

            if let Some(cluster) = index.get(&key).and_then(|i| cells.get_mut(*i)) {
                cluster.add_point(*point);
            } else {
                index.insert(key, cells.len());
                cells.push(Cluster::new(*point));
            }
        }

        Ok(cells)
    }
}
