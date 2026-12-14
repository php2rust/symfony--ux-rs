//! Port of `Symfony\UX\Map\Tests\Distance\DistanceCalculatorTest`.
//!
//! Upstream: symfony/ux-map tests/Distance/DistanceCalculatorTest.php

use rstest::rstest;
use symfony_ux_map::Error;
use symfony_ux_map::distance::distance_calculator::DistanceCalculator;
use symfony_ux_map::distance::distance_calculator_interface::DistanceCalculatorInterface;
use symfony_ux_map::distance::distance_unit::DistanceUnit;
use symfony_ux_map::distance::{
    HaversineDistanceCalculator, SphericalCosineDistanceCalculator, VincentyDistanceCalculator,
};
use symfony_ux_map::point::Point;

use crate::support::point;

/// The anonymous calculator of the test: latitude 1 + longitude 2.
#[derive(Debug)]
struct SumCalculator;

impl DistanceCalculatorInterface for SumCalculator {
    fn calculate_distance(&self, point1: &Point, point2: &Point) -> Result<f64, Error> {
        Ok(point1.get_latitude() + point2.get_longitude())
    }
}

#[test]
fn testCalculateDistanceUseCalculator() {
    let distance_calculator = DistanceCalculator::new(Box::new(SumCalculator), DistanceUnit::Meter);
    assert_eq!(
        0.0_f64.to_bits(),
        distance_calculator
            .calculate_distance(&point(0.0, 0.0), &point(0.0, 0.0))
            .unwrap()
            .to_bits()
    );
    assert_eq!(
        90.0_f64.to_bits(),
        distance_calculator
            .calculate_distance(&point(45.0, 0.0), &point(0.0, 45.0))
            .unwrap()
            .to_bits()
    );
}

#[rstest]
#[case::short_distance_around_the_equator((0.0, 0.0), (0.0, 0.001), 0.25)]
#[case::small_distance_highbury_to_emirates((51.55703, -0.10280), (51.55509, -0.10844), 2.5)]
#[case::moderate_distance_rennes_to_saint_malo((48.1173, -1.6778), (48.6497, -2.0258), 50.0)]
#[case::moderate_distance_paris_to_london((48.8566, 2.3522), (51.5074, -0.1278), 500.0)]
#[case::long_distance_metropolis_to_gotham_city((40.7128, -74.0060), (41.8781, -87.6298), 5000.0)]
#[case::long_distance_new_york_to_los_angeles((40.7128, -74.0060), (34.0522, -118.2437), 10000.0)]
fn testAccuracyAgainstVincenty(
    #[case] point1: (f64, f64),
    #[case] point2: (f64, f64),
    #[case] tolerance: f64,
) {
    let point1 = point(point1.0, point1.1);
    let point2 = point(point2.0, point2.1);
    let reference_distance = VincentyDistanceCalculator
        .calculate_distance(&point1, &point2)
        .unwrap();

    let calculators: [(&str, &dyn DistanceCalculatorInterface); 2] = [
        ("HaversineDistanceCalculator", &HaversineDistanceCalculator),
        (
            "SphericalCosineDistanceCalculator",
            &SphericalCosineDistanceCalculator,
        ),
    ];

    for (name, calculator) in calculators {
        let distance = calculator.calculate_distance(&point1, &point2).unwrap();
        let difference = (reference_distance - distance).abs();

        assert!(
            difference <= tolerance,
            "{name} difference ({difference:.2} m) exceeds tolerance ({tolerance:.2} m)."
        );
    }
}
