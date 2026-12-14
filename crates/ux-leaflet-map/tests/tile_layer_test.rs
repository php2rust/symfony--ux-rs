//! Port of `Symfony\UX\Map\Bridge\Leaflet\Tests\Option\TileLayerTest`.
//!
//! Upstream: symfony/ux-leaflet-map tests/Option/TileLayerTest.php

use php_value::{Value, php_array};
use symfony_ux_leaflet_map::option::TileLayer;

use crate::assert_same;

#[test]
fn testToArray() {
    let tile_layer = TileLayer::new(
        "https://tile.openstreetmap.org/{z}/{x}/{y}.png",
        "© OpenStreetMap contributors",
        php_array!["maxZoom" => 19_i64],
    );

    assert_same(
        &php_array![
            "url" => "https://tile.openstreetmap.org/{z}/{x}/{y}.png",
            "attribution" => "© OpenStreetMap contributors",
            "options" => php_array!["maxZoom" => 19_i64],
        ],
        &tile_layer.to_array(),
    );
    assert_eq!(
        TileLayer::from_value(&Value::Array(tile_layer.to_array())).unwrap(),
        tile_layer
    );
}
