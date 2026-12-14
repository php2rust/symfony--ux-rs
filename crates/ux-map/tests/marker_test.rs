//! Port of `Symfony\UX\Map\Tests\MarkerTest`.
//!
//! Upstream: symfony/ux-map tests/MarkerTest.php

use php_value::{PhpString, Value, php_array};
use symfony_ux_map::element::Element;
use symfony_ux_map::icon::icon::Icon;
use symfony_ux_map::info_window::InfoWindow;
use symfony_ux_map::marker::Marker;

use crate::support::{assert_same, get, get2, point};

const CONTENT: &str = "Capitale de la France, est une grande ville européenne et un centre mondial de l'art, de la mode, de la gastronomie et de la culture.";

#[test]
fn testToArray() {
    let marker = Marker::new(point(48.8566, 2.3522));

    let array = marker.to_array();

    assert_same(
        &php_array![
            "position" => php_array!["lat" => 48.8566, "lng" => 2.3522],
            "title" => Value::Null,
            "infoWindow" => Value::Null,
            "icon" => Value::Null,
            "extra" => get(&array, "extra"),
            "id" => Value::Null,
        ],
        &array,
    );

    let marker = Marker {
        title: Some(PhpString::from("Paris")),
        info_window: Some(InfoWindow {
            content: Some(PhpString::from(CONTENT)),
            opened: true,
            ..InfoWindow::new("<b>Paris</b>")
        }),
        icon: Some(Icon::url("https://example.com/image.png")),
        ..Marker::new(point(48.8566, 2.3522))
    };

    let array = marker.to_array();

    assert_same(
        &php_array![
            "position" => php_array!["lat" => 48.8566, "lng" => 2.3522],
            "title" => "Paris",
            "infoWindow" => php_array![
                "headerContent" => "<b>Paris</b>",
                "content" => CONTENT,
                "position" => Value::Null,
                "opened" => true,
                "autoClose" => true,
                "extra" => get2(&array, "infoWindow", "extra"),
            ],
            "icon" => php_array![
                "type" => "url",
                "width" => 24_i64,
                "height" => 24_i64,
                "url" => "https://example.com/image.png",
            ],
            "extra" => get(&array, "extra"),
            "id" => Value::Null,
        ],
        &array,
    );
}
