//! Port of `Symfony\UX\Map\Tests\Cluster\MortonClusteringAlgorithmTest`.
//!
//! Upstream: symfony/ux-map tests/Cluster/MortonClusteringAlgorithmTest.php

use symfony_ux_map::cluster::{ClusteringAlgorithmInterface, MortonClusteringAlgorithm};

use crate::support::point;

#[test]
fn testSinglePointCreatesSingleCluster() {
    let clusters = MortonClusteringAlgorithm
        .cluster(&[point(10.0, 20.0)], 1.0)
        .unwrap();

    assert_eq!(1, clusters.len());
    let center = clusters[0].get_center().unwrap();
    assert_eq!(
        (10.0, 20.0),
        (center.get_latitude(), center.get_longitude())
    );
    assert_eq!(1, clusters[0].get_points().len());
}

#[test]
fn testPointsWithSameMortonCodeAreClustered() {
    let clusters = MortonClusteringAlgorithm
        .cluster(&[point(45.0, 90.0), point(45.1, 90.1)], 1.0)
        .unwrap();

    assert_eq!(1, clusters.len());
    assert_eq!(2, clusters[0].get_points().len());
}

#[test]
fn testPointsWithDifferentMortonCodeAreNotClustered() {
    let clusters = MortonClusteringAlgorithm
        .cluster(&[point(45.0, 90.0), point(-45.0, -90.0)], 5.0)
        .unwrap();

    assert_eq!(2, clusters.len());
}

#[test]
fn testEmptyPointsArray() {
    assert_eq!(
        0,
        MortonClusteringAlgorithm.cluster(&[], 2.0).unwrap().len()
    );
}

#[test]
fn testZeroZoomLevel() {
    let clusters = MortonClusteringAlgorithm
        .cluster(&[point(10.0, 20.0), point(30.0, 40.0)], 0.0)
        .unwrap();

    assert_eq!(1, clusters.len());
    assert_eq!(2, clusters[0].get_points().len());
}
