//! Port of `Symfony\UX\Map\Tests\PointTest`.
//!
//! Upstream: symfony/ux-map tests/PointTest.php

use php_value::php_array;
use rstest::rstest;
use symfony_ux_map::error::INVALID_ARGUMENT_EXCEPTION;
use symfony_ux_map::point::Point;

use crate::support::{assert_same, expect_error, point};

#[rstest]
#[case::_0(
    91.0,
    0.0,
    "Latitude must be between -90 and 90 degrees, \"91\" given."
)]
#[case::_1(-91.0, 0.0, "Latitude must be between -90 and 90 degrees, \"-91\" given.")]
#[case::_2(
    0.0,
    181.0,
    "Longitude must be between -180 and 180 degrees, \"181\" given."
)]
#[case::_3(0.0, -181.0, "Longitude must be between -180 and 180 degrees, \"-181\" given.")]
fn testInvalidPoint(#[case] latitude: f64, #[case] longitude: f64, #[case] message: &str) {
    expect_error(
        Point::new(latitude, longitude),
        INVALID_ARGUMENT_EXCEPTION,
        Some(message),
    );
}

#[test]
fn testGetLatitude() {
    assert_eq!(
        point(48.8566, 2.3533).get_latitude().to_bits(),
        48.8566_f64.to_bits()
    );
}

#[test]
fn testGetLongitude() {
    assert_eq!(
        point(48.8566, 2.3533).get_longitude().to_bits(),
        2.3533_f64.to_bits()
    );
}

#[test]
fn testToArray() {
    assert_same(
        &php_array!["lat" => 48.8566, "lng" => 2.3533],
        &point(48.8566, 2.3533).to_array(),
    );
}
