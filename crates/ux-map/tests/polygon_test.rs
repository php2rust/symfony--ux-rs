//! Port of `Symfony\UX\Map\Tests\PolygonTest`.
//!
//! Upstream: symfony/ux-map tests/PolygonTest.php

use php_value::{PhpString, Value, php_array};
use symfony_ux_map::element::Element;
use symfony_ux_map::error::INVALID_ARGUMENT_EXCEPTION;
use symfony_ux_map::info_window::InfoWindow;
use symfony_ux_map::polygon::{Points, Polygon};

use crate::support::{assert_same, expect_error, get, get2, point};

#[test]
fn testToArray() {
    let polygon = Polygon {
        info_window: Some(InfoWindow::new("info content")),
        extra: php_array!["foo" => "bar"],
        id: Some(PhpString::from("poly1")),
        ..Polygon::new(Points::Path(vec![point(1.1, 2.2), point(3.3, 4.4)]))
    };

    let array = polygon.to_array();
    assert_same(
        &php_array![
            "points" => php_array![
                php_array!["lat" => 1.1, "lng" => 2.2],
                php_array!["lat" => 3.3, "lng" => 4.4],
            ],
            "infoWindow" => php_array![
                "headerContent" => "info content",
                "content" => Value::Null,
                "position" => Value::Null,
                "opened" => false,
                "autoClose" => true,
                "extra" => get2(&array, "infoWindow", "extra"),
            ],
            "extra" => php_array!["foo" => "bar"],
            "id" => "poly1",
        ],
        &array,
    );
}

#[test]
fn testToArrayMultidimensional() {
    let polygon = Polygon::new(Points::Paths(vec![
        vec![point(1.1, 2.2), point(3.3, 4.4)],
        vec![point(5.5, 6.6)],
    ]));

    let array = polygon.to_array();
    assert_same(
        &php_array![
            "points" => php_array![
                php_array![
                    php_array!["lat" => 1.1, "lng" => 2.2],
                    php_array!["lat" => 3.3, "lng" => 4.4],
                ],
                php_array![php_array!["lat" => 5.5, "lng" => 6.6]],
            ],
            "infoWindow" => Value::Null,
            "extra" => get(&array, "extra"),
            "id" => Value::Null,
        ],
        &array,
    );
}

#[test]
fn testFromArray() {
    let data = php_array![
        "points" => php_array![
            php_array!["lat" => 1.1, "lng" => 2.2],
            php_array!["lat" => 3.3, "lng" => 4.4],
        ],
        "infoWindow" => php_array!["content" => "info content"],
        "extra" => php_array!["foo" => "bar"],
        "id" => "poly1",
    ];

    let polygon = Polygon::from_value(&Value::Array(data)).unwrap();

    let array = polygon.to_array();
    assert_same(
        &php_array![
            "points" => php_array![
                php_array!["lat" => 1.1, "lng" => 2.2],
                php_array!["lat" => 3.3, "lng" => 4.4],
            ],
            "infoWindow" => php_array![
                "headerContent" => Value::Null,
                "content" => "info content",
                "position" => Value::Null,
                "opened" => false,
                "autoClose" => true,
                "extra" => get2(&array, "infoWindow", "extra"),
            ],
            "extra" => php_array!["foo" => "bar"],
            "id" => "poly1",
        ],
        &array,
    );
}

#[test]
fn testFromArrayMultidimensional() {
    let points = php_array![
        php_array![
            php_array!["lat" => 1.1, "lng" => 2.2],
            php_array!["lat" => 3.3, "lng" => 4.4],
        ],
        php_array![php_array!["lat" => 5.5, "lng" => 6.6]],
    ];
    let data = php_array![
        "points" => points.clone(),
        "infoWindow" => php_array!["content" => "info content"],
        "extra" => php_array!["foo" => "bar"],
        "id" => "poly1",
    ];

    let polygon = Polygon::from_value(&Value::Array(data)).unwrap();

    let array = polygon.to_array();
    assert_same(
        &php_array![
            "points" => points,
            "infoWindow" => php_array![
                "headerContent" => Value::Null,
                "content" => "info content",
                "position" => Value::Null,
                "opened" => false,
                "autoClose" => true,
                "extra" => get2(&array, "infoWindow", "extra"),
            ],
            "extra" => php_array!["foo" => "bar"],
            "id" => "poly1",
        ],
        &array,
    );
}

#[test]
fn testFromArrayThrowsExceptionIfPointsMissing() {
    expect_error(
        Polygon::from_value(&Value::Array(php_array!["invalid" => "No points"])),
        INVALID_ARGUMENT_EXCEPTION,
        None,
    );
}
