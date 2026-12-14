//! Port of `Symfony\UX\Map\Tests\InfoWindowTest`.
//!
//! Upstream: symfony/ux-map tests/InfoWindowTest.php

use php_value::{PhpString, php_array};
use symfony_ux_map::info_window::InfoWindow;

use crate::support::{assert_same, get, point};

const CONTENT: &str = "Capitale de la France, est une grande ville européenne et un centre mondial de l'art, de la mode, de la gastronomie et de la culture.";

#[test]
fn testToArray() {
    let info_window = InfoWindow {
        content: Some(PhpString::from(CONTENT)),
        position: Some(point(48.8566, 2.3522)),
        opened: true,
        auto_close: false,
        ..InfoWindow::new("Paris")
    };

    let array = info_window.to_array();

    assert_same(
        &php_array![
            "headerContent" => "Paris",
            "content" => CONTENT,
            "position" => php_array!["lat" => 48.8566, "lng" => 2.3522],
            "opened" => true,
            "autoClose" => false,
            "extra" => get(&array, "extra"),
        ],
        &array,
    );
}
