//! Port of `Symfony\UX\Map\Bridge\Google\Tests\GoogleOptionsTest`.
//!
//! Upstream: symfony/ux-google-map tests/GoogleOptionsTest.php

use php_value::{Value, php_array};
use symfony_ux_google_map::GoogleOptions;
use symfony_ux_google_map::option::GestureHandling;
use symfony_ux_map::map_options_interface::MapOptionsInterface;

use crate::assert_same;

/// `assertEquals($options, GoogleOptions::fromArray($options->toArray()))`.
fn assert_round_trip(options: &GoogleOptions) {
    assert_eq!(
        options,
        &GoogleOptions::from_php_array(&options.to_array()).unwrap()
    );
}

#[test]
fn testWithMinimalConfiguration() {
    let options = GoogleOptions::default();

    assert_same(
        &php_array![
            "mapId" => Value::Null,
            "gestureHandling" => "auto",
            "backgroundColor" => Value::Null,
            "disableDoubleClickZoom" => false,
            "zoomControlOptions" => php_array!["position" => 22_i64],
            "mapTypeControlOptions" => php_array![
                "mapTypeIds" => php_array![],
                "position" => 14_i64,
                "style" => 0_i64,
            ],
            "streetViewControlOptions" => php_array!["position" => 22_i64],
            "fullscreenControlOptions" => php_array!["position" => 20_i64],
        ],
        &options.to_array(),
    );

    assert_round_trip(&options);
}

#[test]
fn testWithMinimalConfigurationAndWithoutControls() {
    let options = GoogleOptions {
        map_id: Some("abcdefgh12345678".into()),
        gesture_handling: GestureHandling::Greedy,
        background_color: Some("#f00".into()),
        disable_double_click_zoom: true,
        zoom_control: false,
        map_type_control: false,
        street_view_control: false,
        fullscreen_control: false,
        ..GoogleOptions::default()
    };

    assert_same(
        &php_array![
            "mapId" => "abcdefgh12345678",
            "gestureHandling" => "greedy",
            "backgroundColor" => "#f00",
            "disableDoubleClickZoom" => true,
        ],
        &options.to_array(),
    );

    assert_round_trip(&options);
}
