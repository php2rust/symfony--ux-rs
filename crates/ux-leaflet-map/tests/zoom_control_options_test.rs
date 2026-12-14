//! Port of `Symfony\UX\Map\Bridge\Leaflet\Tests\Option\ZoomControlOptionsTest`.
//!
//! Upstream: symfony/ux-leaflet-map tests/Option/ZoomControlOptionsTest.php

use php_value::php_array;
use symfony_ux_leaflet_map::option::{ControlPosition, ZoomControlOptions};

use crate::assert_same;

#[test]
fn testToArray() {
    let options = ZoomControlOptions {
        position: ControlPosition::TopLeft,
        ..ZoomControlOptions::default()
    };

    assert_same(
        &php_array![
            "position" => ControlPosition::TopLeft.value(),
            "zoomInText" => "<span aria-hidden=\"true\">+</span>",
            "zoomInTitle" => "Zoom in",
            "zoomOutText" => "<span aria-hidden=\"true\">&#x2212;</span>",
            "zoomOutTitle" => "Zoom out",
        ],
        &options.to_array(),
    );
}
