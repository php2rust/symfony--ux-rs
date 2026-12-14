//! Port of `Symfony\UX\Map\Bridge\Leaflet\Tests\LeafletOptionsTest`.
//!
//! Upstream: symfony/ux-leaflet-map tests/LeafletOptionsTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_ux_leaflet_map::LeafletOptions;
use symfony_ux_leaflet_map::option::TileLayer;
use symfony_ux_map::map_options_interface::MapOptionsInterface;

use crate::assert_same;

const URL: &str = "https://tile.openstreetmap.org/{z}/{x}/{y}.png";
const ATTRIBUTION: &str = "© <a href=\"https://www.openstreetmap.org/copyright\">OpenStreetMap</a>";

/// The default `attributionControlOptions` array.
fn attribution_control_options() -> PhpArray {
    php_array!["position" => "bottomright", "prefix" => "Leaflet"]
}

/// The default `zoomControlOptions` array.
fn zoom_control_options() -> PhpArray {
    php_array![
        "position" => "topleft",
        "zoomInText" => "<span aria-hidden=\"true\">+</span>",
        "zoomInTitle" => "Zoom in",
        "zoomOutText" => "<span aria-hidden=\"true\">&#x2212;</span>",
        "zoomOutTitle" => "Zoom out",
    ]
}

/// `assertEquals($leafletOptions, LeafletOptions::fromArray($leafletOptions->toArray()))`.
fn assert_round_trip(leaflet_options: &LeafletOptions) {
    assert_eq!(
        leaflet_options,
        &LeafletOptions::from_php_array(&leaflet_options.to_array()).unwrap()
    );
}

#[test]
fn testWithMinimalConfiguration() {
    let leaflet_options = LeafletOptions::default();

    assert_same(
        &php_array![
            "tileLayer" => php_array!["url" => URL, "attribution" => ATTRIBUTION, "options" => php_array![]],
            "attributionControlOptions" => attribution_control_options(),
            "zoomControlOptions" => zoom_control_options(),
        ],
        &leaflet_options.to_array(),
    );

    assert_round_trip(&leaflet_options);
}

#[test]
fn testWithMaximumConfiguration() {
    let tile_options = php_array![
        "maxZoom" => 19_i64,
        "minZoom" => 1_i64,
        "maxNativeZoom" => 18_i64,
        "zoomOffset" => 0_i64,
    ];
    let leaflet_options = LeafletOptions {
        tile_layer: Some(TileLayer::new(URL, ATTRIBUTION, tile_options.clone())),
        ..LeafletOptions::default()
    };

    assert_same(
        &php_array![
            "tileLayer" => php_array!["url" => URL, "attribution" => ATTRIBUTION, "options" => tile_options],
            "attributionControlOptions" => attribution_control_options(),
            "zoomControlOptions" => zoom_control_options(),
        ],
        &leaflet_options.to_array(),
    );

    assert_round_trip(&leaflet_options);
}

#[test]
fn testWithTileLayerFalse() {
    let leaflet_options = LeafletOptions {
        tile_layer: None,
        ..LeafletOptions::default()
    };

    assert_same(
        &php_array![
            "tileLayer" => Value::Bool(false),
            "attributionControlOptions" => attribution_control_options(),
            "zoomControlOptions" => zoom_control_options(),
        ],
        &leaflet_options.to_array(),
    );

    assert_round_trip(&leaflet_options);
}

#[test]
fn testWithoutControls() {
    let leaflet_options = LeafletOptions {
        attribution_control: false,
        zoom_control: false,
        ..LeafletOptions::default()
    };

    assert_same(
        &php_array![
            "tileLayer" => php_array!["url" => URL, "attribution" => ATTRIBUTION, "options" => php_array![]],
        ],
        &leaflet_options.to_array(),
    );

    assert_round_trip(&leaflet_options);
}
