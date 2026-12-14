//! Port of `Symfony\UX\Map\Tests\Cluster\ClusteringPerformanceTest`.
//!
//! PHP's `random_int()` becomes a small xorshift generator: the test
//! only times the clustering, so any spread of points serves.
//!
//! Upstream: symfony/ux-map tests/Cluster/ClusteringPerformanceTest.php

use std::time::Instant;

use rstest::rstest;
use symfony_ux_map::cluster::{
    ClusteringAlgorithmInterface, GridClusteringAlgorithm, MortonClusteringAlgorithm,
};
use symfony_ux_map::point::Point;

use crate::support::point;

/// `algorithmProvider()`: the algorithm by name.
fn algorithm(name: &str) -> Box<dyn ClusteringAlgorithmInterface> {
    if name == "grid" {
        Box::new(GridClusteringAlgorithm)
    } else {
        Box::new(MortonClusteringAlgorithm)
    }
}

/// `runPerformanceTest($algorithm, $points, $zoom)`.
fn run_performance_test(name: &str, points: &[Point], zoom: f64) {
    let start_time = Instant::now();
    algorithm(name).cluster(points, zoom).unwrap();
    let elapsed = start_time.elapsed().as_secs_f64();

    assert!(
        elapsed < 2.0,
        "{name} took too long: {elapsed} seconds (zoom {zoom}, {} points)",
        points.len()
    );
}

/// `generatePoints($count, $latMin, $latMax, $lngMin, $lngMax)`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "PHP's (int) casts and int / float division on small values"
)]
fn generate_points(
    count: usize,
    lat_min: f64,
    lat_max: f64,
    lng_min: f64,
    lng_max: f64,
) -> Vec<Point> {
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    let mut random_int = |min: i64, max: i64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        min + (state % ((max - min + 1) as u64)) as i64
    };
    (0..count)
        .map(|_| {
            let lat = random_int((lat_min * 100.0) as i64, (lat_max * 100.0) as i64) as f64 / 100.0;
            let lng = random_int((lng_min * 100.0) as i64, (lng_max * 100.0) as i64) as f64 / 100.0;
            point(lat, lng)
        })
        .collect()
}

#[rstest]
#[case::grid_2("grid", 2.0)]
#[case::morton_2("morton", 2.0)]
#[case::grid_5("grid", 5.0)]
#[case::morton_5("morton", 5.0)]
#[case::grid_8("grid", 8.0)]
#[case::morton_8("morton", 8.0)]
#[cfg_attr(
    windows,
    ignore = "upstream requires an operating system other than Windows"
)]
fn testScenarioRegion50000(#[case] name: &str, #[case] zoom: f64) {
    run_performance_test(name, &generate_points(50000, 48.8, 49.0, 2.2, 2.5), zoom);
}

#[rstest]
#[case::grid_2("grid", 2.0)]
#[case::morton_2("morton", 2.0)]
#[case::grid_5("grid", 5.0)]
#[case::morton_5("morton", 5.0)]
#[case::grid_8("grid", 8.0)]
#[case::morton_8("morton", 8.0)]
#[cfg_attr(
    windows,
    ignore = "upstream requires an operating system other than Windows"
)]
fn testScenarioCountry5000(#[case] name: &str, #[case] zoom: f64) {
    run_performance_test(name, &generate_points(5000, 30.0, 60.0, -10.0, 35.0), zoom);
}

#[rstest]
#[case::grid_2("grid", 2.0)]
#[case::morton_2("morton", 2.0)]
#[case::grid_5("grid", 5.0)]
#[case::morton_5("morton", 5.0)]
#[case::grid_8("grid", 8.0)]
#[case::morton_8("morton", 8.0)]
#[cfg_attr(
    windows,
    ignore = "upstream requires an operating system other than Windows"
)]
fn testScenarioWorld100000(#[case] name: &str, #[case] zoom: f64) {
    run_performance_test(
        name,
        &generate_points(100_000, -90.0, 90.0, -180.0, 180.0),
        zoom,
    );
}
