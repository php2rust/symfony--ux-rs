//! Port of `Symfony\UX\Map\Bridge\Leaflet\Tests\Option\AttributionControlOptionsTest`.
//!
//! Upstream: symfony/ux-leaflet-map tests/Option/AttributionControlOptionsTest.php

use php_value::{PhpString, php_array};
use symfony_ux_leaflet_map::option::{AttributionControlOptions, ControlPosition};

use crate::assert_same;

#[test]
fn testToArray() {
    let options = AttributionControlOptions::default();

    assert_same(
        &php_array![
            "position" => ControlPosition::BottomRight.value(),
            "prefix" => "Leaflet",
        ],
        &options.to_array(),
    );
}

#[test]
fn testToArrayWithDifferentConfiguration() {
    let options = AttributionControlOptions {
        position: ControlPosition::BottomLeft,
        prefix: Some(PhpString::from("Leaflet prefix")),
    };

    assert_same(
        &php_array![
            "position" => ControlPosition::BottomLeft.value(),
            "prefix" => "Leaflet prefix",
        ],
        &options.to_array(),
    );
}
