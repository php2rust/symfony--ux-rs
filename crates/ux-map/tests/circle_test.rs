//! Port of `Symfony\UX\Map\Tests\CircleTest`.
//!
//! Upstream: symfony/ux-map tests/CircleTest.php

use php_value::{PhpString, Value, php_array};
use symfony_ux_map::circle::Circle;
use symfony_ux_map::element::Element;
use symfony_ux_map::error::INVALID_ARGUMENT_EXCEPTION;
use symfony_ux_map::info_window::InfoWindow;

use crate::support::{assert_same, expect_error, get2, point};

#[test]
fn testToArray() {
    let circle = Circle {
        info_window: Some(InfoWindow::new("info content")),
        extra: php_array!["foo" => "bar"],
        id: Some(PhpString::from("circle1")),
        ..Circle::new(point(1.1, 2.2), 500.0).unwrap()
    };

    let array = circle.to_array();
    assert_same(
        &php_array![
            "center" => php_array!["lat" => 1.1, "lng" => 2.2],
            "radius" => 500.0,
            "infoWindow" => php_array![
                "headerContent" => "info content",
                "content" => Value::Null,
                "position" => Value::Null,
                "opened" => false,
                "autoClose" => true,
                "extra" => get2(&array, "infoWindow", "extra"),
            ],
            "extra" => php_array!["foo" => "bar"],
            "id" => "circle1",
        ],
        &array,
    );
}

#[test]
fn testFromArray() {
    let data = php_array![
        "center" => php_array!["lat" => 1.1, "lng" => 2.2],
        "radius" => 500_i64,
        "infoWindow" => php_array!["content" => "info content"],
        "extra" => php_array!["foo" => "bar"],
        "id" => "circle1",
    ];

    let circle = Circle::from_value(&Value::Array(data)).unwrap();

    let array = circle.to_array();
    assert_same(
        &php_array![
            "center" => php_array!["lat" => 1.1, "lng" => 2.2],
            "radius" => 500.0,
            "infoWindow" => php_array![
                "headerContent" => Value::Null,
                "content" => "info content",
                "position" => Value::Null,
                "opened" => false,
                "autoClose" => true,
                "extra" => get2(&array, "infoWindow", "extra"),
            ],
            "extra" => php_array!["foo" => "bar"],
            "id" => "circle1",
        ],
        &array,
    );
}

#[test]
fn testFromArrayThrowsExceptionIfCenterMissing() {
    expect_error(
        Circle::from_value(&Value::Array(
            php_array!["radius" => 500_i64, "invalid" => "No center"],
        )),
        INVALID_ARGUMENT_EXCEPTION,
        None,
    );
}

#[test]
fn testFromArrayThrowsExceptionIfRadiusMissing() {
    expect_error(
        Circle::from_value(&Value::Array(php_array![
            "center" => php_array!["lat" => 1.1, "lng" => 2.2],
            "invalid" => "No radius",
        ])),
        INVALID_ARGUMENT_EXCEPTION,
        None,
    );
}

#[test]
fn testConstructorThrowsExceptionIfRadiusNotPositive() {
    expect_error(
        Circle::new(point(1.1, 2.2), 0.0),
        INVALID_ARGUMENT_EXCEPTION,
        None,
    );
}
