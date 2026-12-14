//! Port of `Symfony\UX\Map\Tests\RectangleTest`.
//!
//! Upstream: symfony/ux-map tests/RectangleTest.php

use php_value::{PhpString, Value, php_array};
use symfony_ux_map::element::Element;
use symfony_ux_map::error::INVALID_ARGUMENT_EXCEPTION;
use symfony_ux_map::info_window::InfoWindow;
use symfony_ux_map::rectangle::Rectangle;

use crate::support::{assert_same, expect_error, get2, point};

#[test]
fn testToArray() {
    let info_window = InfoWindow::new("Hello");

    let rectangle = Rectangle {
        info_window: Some(info_window.clone()),
        extra: php_array!["foo" => "bar"],
        id: Some(PhpString::from("rect1")),
        ..Rectangle::new(point(1.0, 2.0), point(3.0, 4.0))
    };

    let array = rectangle.to_array();
    assert_same(
        &php_array![
            "southWest" => php_array!["lat" => 1.0, "lng" => 2.0],
            "northEast" => php_array!["lat" => 3.0, "lng" => 4.0],
            "infoWindow" => info_window.to_array(),
            "extra" => php_array!["foo" => "bar"],
            "id" => "rect1",
        ],
        &array,
    );
}

#[test]
fn testFromArray() {
    let data = php_array![
        "southWest" => php_array!["lat" => 1.0, "lng" => 2.0],
        "northEast" => php_array!["lat" => 3.0, "lng" => 4.0],
        "infoWindow" => php_array!["content" => "Hello"],
        "extra" => php_array!["foo" => "bar"],
        "id" => "rect1",
    ];

    let rectangle = Rectangle::from_value(&Value::Array(data)).unwrap();

    let array = rectangle.to_array();
    assert_same(
        &php_array![
            "southWest" => php_array!["lat" => 1.0, "lng" => 2.0],
            "northEast" => php_array!["lat" => 3.0, "lng" => 4.0],
            "infoWindow" => php_array![
                "headerContent" => Value::Null,
                "content" => "Hello",
                "position" => Value::Null,
                "opened" => false,
                "autoClose" => true,
                "extra" => get2(&array, "infoWindow", "extra"),
            ],
            "extra" => php_array!["foo" => "bar"],
            "id" => "rect1",
        ],
        &array,
    );
}

#[test]
fn testFromArrayThrowsExceptionIfSouthWestMissing() {
    expect_error(
        Rectangle::from_value(&Value::Array(php_array![
            "northEast" => php_array!["lat" => 3.0, "lng" => 4.0],
        ])),
        INVALID_ARGUMENT_EXCEPTION,
        None,
    );
}

#[test]
fn testFromArrayThrowsExceptionIfNorthEastMissing() {
    expect_error(
        Rectangle::from_value(&Value::Array(php_array![
            "southWest" => php_array!["lat" => 1.0, "lng" => 2.0],
        ])),
        INVALID_ARGUMENT_EXCEPTION,
        None,
    );
}
