//! Port of `Symfony\UX\Map\Tests\MapFactoryTest`: `Map::fromArray()`.
//!
//! Upstream: symfony/ux-map tests/MapFactoryTest.php

#![expect(
    clippy::unreadable_literal,
    reason = "upstream's coordinates, written as in PHP"
)]

use php_value::{PhpArray, PhpString, Value, php_array};
use symfony_ux_map::info_window::InfoWindow;
use symfony_ux_map::map::Map;
use symfony_ux_map::marker::Marker;
use symfony_ux_map::polygon::{Points, Polygon};

use crate::dummy_options;
use crate::support::{assert_equals, assert_same_value, expect_error, get, point};

/// `createMapArray()`.
fn create_map_array() -> PhpArray {
    let points = php_array![
        php_array!["lat" => 48.858844, "lng" => 2.294351],
        php_array!["lat" => 48.853, "lng" => 2.3499],
        php_array!["lat" => 48.8566, "lng" => 2.3522],
    ];
    php_array![
        "center" => php_array!["lat" => 48.8566, "lng" => 2.3522],
        "zoom" => 12_i64,
        "markers" => php_array![php_array![
            "position" => php_array!["lat" => 48.8566, "lng" => 2.3522],
            "title" => "Paris",
            "infoWindow" => php_array![
                "headerContent" => "Paris",
                "content" => "Paris, the city of lights",
            ],
        ]],
        "polygons" => php_array![php_array![
            "points" => points.clone(),
            "infoWindow" => php_array!["headerContent" => "Polygon 1", "content" => "Polygon 1"],
        ]],
        "polylines" => php_array![php_array![
            "points" => points,
            "infoWindow" => php_array!["headerContent" => "Polyline 1", "content" => "Polyline 1"],
        ]],
    ]
}

/// `$array[$k1][$k2]...`.
fn path(value: &Value, keys: &[Value]) -> Value {
    let mut current = value.clone();
    for key in keys {
        current = match (&current, key) {
            (Value::Array(array), Value::String(s)) => get(array, &s.to_string_lossy()),
            (Value::Array(array), Value::Int(i)) => array
                .get(&php_value::Key::Int(*i))
                .cloned()
                .unwrap_or(Value::Null),
            _ => Value::Null,
        };
    }
    current
}

/// A key of [`path`].
fn k(key: &str) -> Value {
    Value::from(key)
}

#[test]
fn testFromArray() {
    let _registered = dummy_options::register_to_normalizer();
    let array = Value::Array(create_map_array());
    let Value::Array(input) = &array else {
        unreachable!()
    };
    let map = Map::from_array(input).unwrap();
    let out = Value::Array(map.to_array().unwrap());

    assert_equals(
        &path(&array, &[k("center"), k("lat")]),
        &path(&out, &[k("center"), k("lat")]),
    );
    assert_equals(
        &path(&array, &[k("center"), k("lng")]),
        &path(&out, &[k("center"), k("lng")]),
    );

    assert_equals(&Value::Float(12.0), &path(&out, &[k("zoom")]));

    let first = Value::Int(0);
    for (kind, title_key) in [
        ("markers", None),
        ("polygons", Some("points")),
        ("polylines", Some("points")),
    ] {
        let Value::Array(elements) = path(&out, &[k(kind)]) else {
            panic!("{kind}");
        };
        assert_eq!(1, elements.len());
        if let Some(points) = title_key {
            assert_equals(
                &path(&array, &[k(kind), first.clone(), k(points)]),
                &path(&out, &[k(kind), first.clone(), k(points)]),
            );
        } else {
            for key in ["lat", "lng"] {
                assert_equals(
                    &path(&array, &[k(kind), first.clone(), k("position"), k(key)]),
                    &path(&out, &[k(kind), first.clone(), k("position"), k(key)]),
                );
            }
            assert_same_value(
                &path(&array, &[k(kind), first.clone(), k("title")]),
                &path(&out, &[k(kind), first.clone(), k("title")]),
            );
        }
        for key in ["headerContent", "content"] {
            assert_same_value(
                &path(&array, &[k(kind), first.clone(), k("infoWindow"), k(key)]),
                &path(&out, &[k(kind), first.clone(), k("infoWindow"), k(key)]),
            );
        }
    }
}

#[test]
fn testToArrayFromArray() {
    let _registered = dummy_options::register_to_normalizer();
    let mut map = Map::default();
    map.center(point(48.8566, 2.3522))
        .zoom(12.0)
        .unwrap()
        .add_marker(Marker {
            title: Some(PhpString::from("Paris")),
            info_window: Some(InfoWindow {
                extra: php_array!["color" => "red"],
                ..InfoWindow::new("Welcome to Paris, the city of lights")
            }),
            extra: php_array!["color" => "blue"],
            ..Marker::new(point(48.8566, 2.3522))
        })
        .add_marker(Marker {
            title: Some(PhpString::from("Bordeaux")),
            info_window: Some(InfoWindow {
                extra: php_array!["color" => "red"],
                ..InfoWindow::new("Welcome to Bordeaux, the city of wine")
            }),
            extra: php_array!["color" => "blue"],
            ..Marker::new(point(44.837789, -0.57918))
        })
        .add_polygon(Polygon {
            info_window: Some(InfoWindow {
                content: Some(PhpString::from("Polygon 1")),
                extra: php_array!["color" => "red"],
                ..InfoWindow::new("Polygon 1")
            }),
            extra: php_array!["color" => "blue"],
            ..Polygon::new(Points::Path(vec![
                point(48.858844, 2.294351),
                point(48.853, 2.3499),
                point(48.8566, 2.3522),
            ]))
        });

    let new_map = Map::from_array(&map.to_array().unwrap()).unwrap();

    assert_equals(
        &Value::Array(map.to_array().unwrap()),
        &Value::Array(new_map.to_array().unwrap()),
    );
}

/// `Map::fromArray($array)` with `$array[$key] = $value`.
fn from_array_with(key: &str, value: Value) -> Result<Map, symfony_ux_map::Error> {
    let _registered = dummy_options::register_to_normalizer();
    let mut array = create_map_array();
    array.insert(key, value);
    Map::from_array(&array)
}

#[test]
fn testFromArrayWithInvalidCenter() {
    expect_error(
        from_array_with("center", Value::from("invalid")),
        "TypeError",
        None,
    );
}

#[test]
fn testFromArrayWithInvalidZoom() {
    expect_error(
        from_array_with("zoom", Value::from("invalid")),
        "TypeError",
        None,
    );
}

#[test]
fn testFromArrayWithInvalidMarkers() {
    expect_error(
        from_array_with("markers", Value::from("invalid")),
        "InvalidArgumentException",
        Some("The \"markers\" parameter must be an array."),
    );
}

#[test]
fn testFromArrayWithInvalidMarker() {
    expect_error(
        from_array_with("markers", Value::Array(php_array![php_array!["invalid"]])),
        "InvalidArgumentException",
        Some("The \"position\" parameter is required."),
    );
}

#[test]
fn testFromArrayWithInvalidPolygons() {
    expect_error(
        from_array_with("polygons", Value::from("invalid")),
        "InvalidArgumentException",
        Some("The \"polygons\" parameter must be an array."),
    );
}

#[test]
fn testFromArrayWithInvalidPolygon() {
    expect_error(
        from_array_with("polygons", Value::Array(php_array![php_array!["invalid"]])),
        "InvalidArgumentException",
        Some("The \"points\" parameter is required."),
    );
}

#[test]
fn testFromArrayWithInvalidPolylines() {
    expect_error(
        from_array_with("polylines", Value::from("invalid")),
        "InvalidArgumentException",
        Some("The \"polylines\" parameter must be an array."),
    );
}

#[test]
fn testFromArrayWithInvalidPolyline() {
    expect_error(
        from_array_with("polylines", Value::Array(php_array![php_array!["invalid"]])),
        "InvalidArgumentException",
        Some("The \"points\" parameter is required."),
    );
}
