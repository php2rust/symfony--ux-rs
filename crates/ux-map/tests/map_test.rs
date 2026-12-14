//! Port of `Symfony\UX\Map\Tests\MapTest`.
//!
//! Upstream: symfony/ux-map tests/MapTest.php

#![expect(
    clippy::unreadable_literal,
    reason = "upstream's coordinates, written as in PHP"
)]
#![expect(
    clippy::disallowed_types,
    reason = "options are shared objects (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Value, php_array};
use rstest::rstest;
use symfony_ux_map::circle::Circle;
use symfony_ux_map::error::INVALID_ARGUMENT_EXCEPTION;
use symfony_ux_map::info_window::InfoWindow;
use symfony_ux_map::map::{Map, MapArgs};
use symfony_ux_map::marker::Marker;
use symfony_ux_map::point::Point;
use symfony_ux_map::polygon::{Points, Polygon};
use symfony_ux_map::polyline::Polyline;
use symfony_ux_map::rectangle::Rectangle;

use crate::dummy_options::{self, DummyOptions};
use crate::support::{assert_equals, assert_same, expect_error, get, point};

/// `new InfoWindow($headerContent, $content, $position, $opened,
/// $autoClose)`.
fn info_window(header: &str, content: &str, position: Point, opened: bool) -> InfoWindow {
    InfoWindow {
        content: Some(PhpString::from(content)),
        position: Some(position),
        opened,
        auto_close: true,
        ..InfoWindow::new(header)
    }
}

/// `['lat' => $lat, 'lng' => $lng]`.
fn latlng(lat: f64, lng: f64) -> PhpArray {
    php_array!["lat" => lat, "lng" => lng]
}

/// An info window's array form.
fn info_window_array(
    header: &str,
    content: &str,
    position: PhpArray,
    opened: bool,
    extra: PhpArray,
) -> PhpArray {
    php_array![
        "headerContent" => header,
        "content" => content,
        "position" => position,
        "opened" => opened,
        "autoClose" => true,
        "extra" => extra,
    ]
}

/// The array form of an element without an id and with no extra data.
fn element(mut fields: PhpArray) -> PhpArray {
    fields.insert("extra", Value::Array(PhpArray::new()));
    fields.insert("id", Value::Null);
    fields
}

#[test]
fn testCenterValidation() {
    let _registered = dummy_options::register_to_normalizer();
    let map = Map::default();
    expect_error(
        map.to_array(),
        INVALID_ARGUMENT_EXCEPTION,
        Some(
            "The map \"center\" must be explicitly set when not enabling \"fitBoundsToMarkers\" feature.",
        ),
    );
}

#[test]
fn testZoomValidation() {
    let _registered = dummy_options::register_to_normalizer();
    let map = Map::from_args(MapArgs {
        center: Some(point(48.8566, 2.3522)),
        ..MapArgs::default()
    })
    .unwrap();
    expect_error(
        map.to_array(),
        INVALID_ARGUMENT_EXCEPTION,
        Some(
            "The map \"zoom\" must be explicitly set when not enabling \"fitBoundsToMarkers\" feature.",
        ),
    );
}

/// The array of a map without elements.
fn empty_map_array(
    center: Value,
    zoom: Value,
    fit_bounds_to_markers: bool,
    options: Value,
) -> PhpArray {
    php_array![
        "center" => center,
        "zoom" => zoom,
        "fitBoundsToMarkers" => fit_bounds_to_markers,
        "options" => options,
        "markers" => php_array![],
        "polygons" => php_array![],
        "polylines" => php_array![],
        "circles" => php_array![],
        "rectangles" => php_array![],
        "extra" => Value::Null,
        "minZoom" => Value::Null,
        "maxZoom" => Value::Null,
    ]
}

#[test]
fn testZoomAndCenterCanBeOmittedIfFitBoundsToMarkers() {
    let _registered = dummy_options::register_to_normalizer();
    let map = Map::from_args(MapArgs {
        fit_bounds_to_markers: true,
        ..MapArgs::default()
    })
    .unwrap();

    let array = map.to_array().unwrap();

    assert_same(
        &empty_map_array(Value::Null, Value::Null, true, get(&array, "options")),
        &array,
    );
}

#[test]
fn testWithMinimumConfiguration() {
    let _registered = dummy_options::register_to_normalizer();
    let mut map = Map::default();
    map.center(point(48.8566, 2.3522)).zoom(6.0).unwrap();

    let array = map.to_array().unwrap();

    assert_same(
        &empty_map_array(
            Value::Array(latlng(48.8566, 2.3522)),
            Value::Float(6.0),
            false,
            get(&array, "options"),
        ),
        &array,
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "upstream's test")]
fn testWithMaximumConfiguration() {
    let _registered = dummy_options::register_to_normalizer();
    let mut map = Map::default();
    map.center(point(48.8566, 2.3522))
        .zoom(6.0)
        .unwrap()
        .min_zoom(3.0)
        .unwrap()
        .max_zoom(15.0)
        .unwrap()
        .fit_bounds_to_markers(true)
        .options(Arc::new(DummyOptions::new("1a2b3c4d5e", "roadmap")))
        .add_marker(Marker {
            title: Some(PhpString::from("Paris")),
            info_window: Some(InfoWindow {
                extra: php_array!["baz" => "qux"],
                ..info_window("<b>Paris</b>", "Paris", point(48.8566, 2.3522), false)
            }),
            extra: php_array!["foo" => "bar"],
            ..Marker::new(point(48.8566, 2.3522))
        })
        .add_marker(Marker {
            title: Some(PhpString::from("Lyon")),
            info_window: Some(info_window(
                "<b>Lyon</b>",
                "Lyon",
                point(45.764, 4.8357),
                true,
            )),
            ..Marker::new(point(45.764, 4.8357))
        })
        .add_marker(Marker {
            title: Some(PhpString::from("Marseille")),
            info_window: Some(info_window(
                "<b>Marseille</b>",
                "Marseille",
                point(43.2965, 5.3698),
                true,
            )),
            ..Marker::new(point(43.2965, 5.3698))
        })
        .add_polygon(Polygon::new(Points::Path(vec![
            point(48.858844, 2.294351),
            point(48.853, 2.3499),
            point(48.8566, 2.3522),
        ])))
        .add_polygon(Polygon {
            info_window: Some(info_window(
                "<b>Polygon 2</b>",
                "A polygon around Lyon with some additional info.",
                point(45.764, 4.8357),
                true,
            )),
            ..Polygon::new(Points::Path(vec![
                point(45.764043, 4.835659),
                point(45.75, 4.85),
                point(45.77, 4.82),
            ]))
        })
        .add_polyline(Polyline::new(vec![
            point(48.858844, 2.294351),
            point(48.853, 2.3499),
            point(48.8566, 2.3522),
        ]))
        .add_polyline(Polyline {
            info_window: Some(info_window(
                "<b>Polyline 2</b>",
                "A polyline around Lyon with some additional info.",
                point(45.764, 4.8357),
                true,
            )),
            ..Polyline::new(vec![
                point(45.764043, 4.835659),
                point(45.75, 4.85),
                point(45.77, 4.82),
            ])
        })
        .add_circle(Circle {
            info_window: Some(info_window(
                "<b>Circle around Paris</b>",
                "A circle with a radius of 500 meters around Paris.",
                point(48.8566, 2.3522),
                true,
            )),
            ..Circle::new(point(48.8566, 2.3522), 500.0).unwrap()
        })
        .add_circle(Circle {
            info_window: Some(info_window(
                "<b>Circle around Lyon</b>",
                "A circle with a radius of 300 meters around Lyon.",
                point(45.764, 4.8357),
                true,
            )),
            ..Circle::new(point(45.764, 4.8357), 300.0).unwrap()
        })
        .add_rectangle(Rectangle {
            info_window: Some(info_window(
                "<b>Rectangle around Paris</b>",
                "A rectangle around Paris.",
                point(48.8566, 2.3522),
                true,
            )),
            ..Rectangle::new(point(48.853, 2.3499), point(48.8566, 2.3522))
        })
        .add_rectangle(Rectangle {
            info_window: Some(info_window(
                "<b>Rectangle around Lyon</b>",
                "A rectangle around Lyon.",
                point(45.764, 4.8357),
                true,
            )),
            ..Rectangle::new(point(45.75, 4.85), point(45.77, 4.82))
        })
        .extra(php_array![
            "foo" => "bar",
            "bar" => true,
            "baz" => php_array!["qux" => "quux"],
        ]);

    let lyon_polygon = php_array![
        latlng(45.764043, 4.835659),
        latlng(45.75, 4.85),
        latlng(45.77, 4.82),
    ];
    let paris_polygon = php_array![
        latlng(48.858844, 2.294351),
        latlng(48.853, 2.3499),
        latlng(48.8566, 2.3522),
    ];

    let expected = php_array![
        "center" => latlng(48.8566, 2.3522),
        "zoom" => 6.0,
        "minZoom" => 3.0,
        "maxZoom" => 15.0,
        "fitBoundsToMarkers" => true,
        "options" => php_array![
            "@provider" => "dummy",
            "mapId" => "1a2b3c4d5e",
            "mapType" => "roadmap",
        ],
        "markers" => php_array![
            php_array![
                "position" => latlng(48.8566, 2.3522),
                "title" => "Paris",
                "infoWindow" => info_window_array("<b>Paris</b>", "Paris", latlng(48.8566, 2.3522), false, php_array!["baz" => "qux"]),
                "icon" => Value::Null,
                "extra" => php_array!["foo" => "bar"],
                "id" => Value::Null,
            ],
            element(php_array![
                "position" => latlng(45.764, 4.8357),
                "title" => "Lyon",
                "infoWindow" => info_window_array("<b>Lyon</b>", "Lyon", latlng(45.764, 4.8357), true, php_array![]),
                "icon" => Value::Null,
            ]),
            element(php_array![
                "position" => latlng(43.2965, 5.3698),
                "title" => "Marseille",
                "infoWindow" => info_window_array("<b>Marseille</b>", "Marseille", latlng(43.2965, 5.3698), true, php_array![]),
                "icon" => Value::Null,
            ]),
        ],
        "polygons" => php_array![
            element(php_array!["points" => paris_polygon.clone(), "infoWindow" => Value::Null]),
            element(php_array![
                "points" => lyon_polygon.clone(),
                "infoWindow" => info_window_array("<b>Polygon 2</b>", "A polygon around Lyon with some additional info.", latlng(45.764, 4.8357), true, php_array![]),
            ]),
        ],
        "polylines" => php_array![
            element(php_array!["points" => paris_polygon, "infoWindow" => Value::Null]),
            element(php_array![
                "points" => lyon_polygon,
                "infoWindow" => info_window_array("<b>Polyline 2</b>", "A polyline around Lyon with some additional info.", latlng(45.764, 4.8357), true, php_array![]),
            ]),
        ],
        "circles" => php_array![
            element(php_array![
                "center" => latlng(48.8566, 2.3522),
                "radius" => 500_i64,
                "infoWindow" => info_window_array("<b>Circle around Paris</b>", "A circle with a radius of 500 meters around Paris.", latlng(48.8566, 2.3522), true, php_array![]),
            ]),
            element(php_array![
                "center" => latlng(45.764, 4.8357),
                "radius" => 300_i64,
                "infoWindow" => info_window_array("<b>Circle around Lyon</b>", "A circle with a radius of 300 meters around Lyon.", latlng(45.764, 4.8357), true, php_array![]),
            ]),
        ],
        "rectangles" => php_array![
            element(php_array![
                "southWest" => latlng(48.853, 2.3499),
                "northEast" => latlng(48.8566, 2.3522),
                "infoWindow" => info_window_array("<b>Rectangle around Paris</b>", "A rectangle around Paris.", latlng(48.8566, 2.3522), true, php_array![]),
            ]),
            element(php_array![
                "southWest" => latlng(45.75, 4.85),
                "northEast" => latlng(45.77, 4.82),
                "infoWindow" => info_window_array("<b>Rectangle around Lyon</b>", "A rectangle around Lyon.", latlng(45.764, 4.8357), true, php_array![]),
            ]),
        ],
        "extra" => php_array![
            "foo" => "bar",
            "bar" => true,
            "baz" => php_array!["qux" => "quux"],
        ],
    ];

    assert_equals(
        &Value::Array(expected),
        &Value::Array(map.to_array().unwrap()),
    );
}

#[rstest]
#[case::_0(Some(-1.0), None, None, "The \"minZoom\" must be greater than or equal to 0.")]
#[case::_1(None, Some(-1.0), None, "The \"zoom\" must be greater than or equal to 0.")]
#[case::_2(None, None, Some(-1.0), "The \"maxZoom\" must be greater than or equal to 0.")]
#[case::_3(
    Some(5.0),
    Some(2.0),
    None,
    "The \"zoom\" must be greater than or equal to \"minZoom\"."
)]
#[case::_4(
    None,
    Some(5.0),
    Some(2.0),
    "The \"zoom\" must be less than or equal to \"maxZoom\"."
)]
#[case::_5(
    Some(2.1),
    None,
    Some(2.0),
    "The \"minZoom\" must be less than or equal to \"maxZoom\"."
)]
fn testZoomsValidation(
    #[case] min_zoom: Option<f64>,
    #[case] zoom: Option<f64>,
    #[case] max_zoom: Option<f64>,
    #[case] message: &str,
) {
    let _registered = dummy_options::register_to_normalizer();
    expect_error(
        Map::from_args(MapArgs {
            zoom,
            min_zoom,
            max_zoom,
            ..MapArgs::default()
        }),
        INVALID_ARGUMENT_EXCEPTION,
        Some(message),
    );
}
