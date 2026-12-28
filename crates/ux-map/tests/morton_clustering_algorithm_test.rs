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

#[test]
fn testPointsAreClusteredByLatitudeAndLongitude() {
    let point1 = point(10.0, 20.0);
    let point2 = point(60.0, 20.0);
    let point3 = point(10.0, 60.0);

    let clusters = MortonClusteringAlgorithm
        .cluster(&[point1, point2, point3], 2.0)
        .unwrap();

    assert_eq!(2, clusters.len());
    assert_eq!([point1, point3], clusters[0].get_points()[..]);
    assert_eq!([point2], clusters[1].get_points()[..]);
}

#[test]
fn testDistantPointsAreNotClusteredAtHighZoom() {
    let clusters = MortonClusteringAlgorithm
        .cluster(&[point(0.0, -180.0), point(0.0, 0.0)], 17.0)
        .unwrap();

    assert_eq!(2, clusters.len());
}
