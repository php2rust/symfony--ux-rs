//! Port of `Symfony\UX\Map\Tests\Cluster\GridClusteringAlgorithmTest`.
//!
//! Upstream: symfony/ux-map tests/Cluster/GridClusteringAlgorithmTest.php

use symfony_ux_map::cluster::{ClusteringAlgorithmInterface, GridClusteringAlgorithm};

use crate::support::point;

#[test]
fn testSinglePointCreatesSingleCluster() {
    let clusters = GridClusteringAlgorithm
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
fn testPointsInSameGridAreClusteredTogether() {
    let clusters = GridClusteringAlgorithm
        .cluster(&[point(10.0, 20.0), point(10.1, 20.1)], 1.0)
        .unwrap();

    assert_eq!(
        1,
        clusters.len(),
        "One cluster should have been created due to the low zoom value."
    );
    assert_eq!(2, clusters[0].get_points().len());
    let center = clusters[0].get_center().unwrap();
    assert!((10.05 - center.get_latitude()).abs() <= 0.0001);
    assert!((20.05 - center.get_longitude()).abs() <= 0.0001);
}

#[test]
fn testPointsInDifferentGridsAreNotClustered() {
    let clusters = GridClusteringAlgorithm
        .cluster(&[point(10.0, 20.0), point(-10.0, -20.0)], 5.0)
        .unwrap();

    assert_eq!(
        2,
        clusters.len(),
        "Two clusters should have created due to the high zoom value."
    );
}

#[test]
fn testEmptyPointsArray() {
    assert_eq!(0, GridClusteringAlgorithm.cluster(&[], 2.0).unwrap().len());
}

#[test]
fn testLargeCoordinates() {
    let clusters = GridClusteringAlgorithm
        .cluster(&[point(89.9, 179.9), point(-89.9, -179.9)], 3.0)
        .unwrap();

    assert!(
        !clusters.is_empty(),
        "assertGreaterThanOrEqual(1, count($clusters))"
    );
}

#[test]
fn testZeroZoomLevel() {
    let clusters = GridClusteringAlgorithm
        .cluster(&[point(10.0, 20.0), point(30.0, 40.0)], 0.0)
        .unwrap();

    assert_eq!(1, clusters.len());
    assert_eq!(2, clusters[0].get_points().len());
}

#[test]
fn testDistantPointsAreNotClusteredAtHighZoom() {
    let clusters = GridClusteringAlgorithm
        .cluster(&[point(0.0, -180.0), point(-90.0, -179.998)], 18.0)
        .unwrap();

    assert_eq!(2, clusters.len());
}

#[test]
fn testPointsOnTheAntimeridianAreNotClusteredWithTheNextRow() {
    let clusters = GridClusteringAlgorithm
        .cluster(&[point(-90.0, 180.0), point(90.0, -180.0)], 1.0)
        .unwrap();

    assert_eq!(2, clusters.len());
}
