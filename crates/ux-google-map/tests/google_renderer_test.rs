//! Port of `Symfony\UX\Map\Bridge\Google\Tests\GoogleRendererTest`: each
//! case renders a map and compares it with the snapshot file upstream's
//! test wrote (`tests/data/snapshots`, copied from upstream's
//! `tests/__snapshots__`; the snapshot library drops the `"` of a data
//! set name from the file name).
//!
//! Upstream: symfony/ux-google-map tests/GoogleRendererTest.php

#![expect(
    clippy::disallowed_types,
    reason = "elements and services are shared (Arc), as PHP shares objects"
)]

use std::path::PathBuf;
use std::sync::Arc;

use php_value::{PhpArray, PhpString, php_array};
use rstest::rstest;
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use symfony_ux_google_map::GoogleOptions;
use symfony_ux_google_map::renderer::GoogleRenderer;
use symfony_ux_google_map::renderer::google_renderer::GoogleRendererOptions;
use symfony_ux_icons::exception::Error as IconError;
use symfony_ux_icons::icon_renderer_interface::IconRendererInterface;
use symfony_ux_map::circle::Circle;
use symfony_ux_map::elements::ElementOrId;
use symfony_ux_map::icon::icon::Icon;
use symfony_ux_map::icon::ux_icon_renderer::UxIconRenderer;
use symfony_ux_map::info_window::InfoWindow;
use symfony_ux_map::map::Map;
use symfony_ux_map::marker::Marker;
use symfony_ux_map::point::Point;
use symfony_ux_map::polygon::{Points, Polygon};
use symfony_ux_map::polyline::Polyline;
use symfony_ux_map::rectangle::Rectangle;
use symfony_ux_map::test::renderer_test_case;

/// The anonymous `IconRendererInterface` of the "markers with icons" case.
struct SvgIconRenderer;

impl IconRendererInterface for SvgIconRenderer {
    fn render_icon(&self, _name: &str, _attributes: &PhpArray) -> Result<String, IconError> {
        Ok(String::from(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\">...</svg>",
        ))
    }
}

/// `new GoogleRenderer(new StimulusHelper(null), new UxIconRenderer(null), ...$options)`.
fn renderer(options: GoogleRendererOptions) -> GoogleRenderer {
    GoogleRenderer::new(
        StimulusHelper::new(None),
        Arc::new(UxIconRenderer::new(None)),
        options,
    )
}

/// `key: 'api_key'`.
fn api_key() -> GoogleRendererOptions {
    GoogleRendererOptions::new("api_key")
}

/// `'my_api_key', defaultMapId: 'DefaultMapId'`.
fn with_default_map_id() -> GoogleRendererOptions {
    GoogleRendererOptions {
        default_map_id: Some(PhpString::from("DefaultMapId")),
        ..GoogleRendererOptions::new("my_api_key")
    }
}

/// `new Point($latitude, $longitude)`.
fn point(latitude: f64, longitude: f64) -> Point {
    Point::new(latitude, longitude).unwrap()
}

/// `new Map()->center(new Point(48.8566, 2.3522))->zoom(12)`.
fn map() -> Map {
    let mut map = Map::default();
    map.center(point(48.8566, 2.3522)).zoom(12.0).unwrap();
    map
}

/// `new InfoWindow(content: $content)`.
fn info_window(content: &str) -> InfoWindow {
    InfoWindow {
        header_content: None,
        content: Some(PhpString::from(content)),
        ..InfoWindow::new("")
    }
}

/// A marker with a title and an id.
fn marker(position: Point, title: &str, info: Option<InfoWindow>, id: Option<&str>) -> Arc<Marker> {
    Arc::new(Marker {
        title: Some(PhpString::from(title)),
        info_window: info,
        id: id.map(PhpString::from),
        ..Marker::new(position)
    })
}

/// The three points the polygon and polyline cases use.
fn paris_points() -> Vec<Point> {
    vec![
        point(48.8566, 2.3522),
        point(48.8566, 2.3522),
        point(48.8566, 2.3522),
    ]
}

/// The other three points of those cases.
fn other_points() -> Vec<Point> {
    vec![point(1.1, 2.2), point(3.3, 4.4), point(5.5, 6.6)]
}

/// `new Circle(center: $center, radius: $radius, infoWindow: new InfoWindow(content: 'Circle'))`.
fn circle(center: Point, radius: f64) -> Circle {
    Circle {
        info_window: Some(info_window("Circle")),
        ..Circle::new(center, radius).unwrap()
    }
}

/// `new Rectangle(southWest: $south_west, northEast: $north_east, infoWindow: new InfoWindow(content: 'Rectangle'))`.
fn rectangle(south_west: Point, north_east: Point) -> Rectangle {
    Rectangle {
        info_window: Some(info_window("Rectangle")),
        ..Rectangle::new(south_west, north_east)
    }
}

/// `new GoogleOptions(zoomControl: $enable, mapTypeControl: $enable, ...)`.
fn controls(enable: bool) -> Arc<GoogleOptions> {
    Arc::new(GoogleOptions {
        zoom_control: enable,
        map_type_control: enable,
        street_view_control: enable,
        fullscreen_control: enable,
        ..GoogleOptions::default()
    })
}

/// `provideTestRenderMap()`: the renderer, the map and the attributes
/// of a case.
#[expect(clippy::too_many_lines, reason = "upstream's data provider")]
fn provide_test_render_map(name: &str) -> (GoogleRenderer, Map, PhpArray) {
    let marker1 = marker(point(48.8566, 2.3522), "Paris", None, Some("marker1"));
    let marker2 = marker(
        point(48.8566, 2.3522),
        "Lyon",
        Some(info_window("Lyon")),
        Some("marker2"),
    );
    let marker3 = marker(point(45.8566, 2.3522), "Dijon", None, Some("marker3"));

    let mut map = map();
    let mut attributes = PhpArray::new();
    let mut renderer = renderer(api_key());
    match name {
        "simple map, with minimum options" => {}
        "with every options" => {
            renderer = self::renderer(GoogleRendererOptions {
                v: Some("quarterly".into()),
                language: Some("fr".into()),
                region: Some("FR".into()),
                libraries: php_array!["places", "geometry"],
                auth_referrer_policy: Some("origin".into()),
                map_ids: php_array!["MyMapId1", "MyMapId2"],
                channel: Some("my-channel".into()),
                solution_channel: Some("my-solution-channel".into()),
                ..api_key()
            });
        }
        "with custom attributes" => {
            attributes = php_array!["data-controller" => "my-custom-controller", "class" => "map"];
        }
        "with markers and infoWindows" => {
            map.add_marker(Arc::clone(&marker1)).add_marker(marker(
                point(48.8566, 2.3522),
                "Lyon",
                Some(info_window("Lyon")),
                None,
            ));
        }
        "with all markers removed" => {
            map.add_marker(Arc::clone(&marker1))
                .add_marker(Arc::clone(&marker2))
                .remove_marker(ElementOrId::Element(&marker1))
                .remove_marker(ElementOrId::Id("marker2"));
        }
        "with all markers removed with removeAllMarkers()" => {
            map.add_marker(Arc::clone(&marker1))
                .add_marker(Arc::clone(&marker2))
                .remove_all_markers();
        }
        "with marker remove and new ones added" => {
            map.add_marker(Arc::clone(&marker3))
                .remove_marker(ElementOrId::Element(&marker3))
                .add_marker(Arc::clone(&marker1))
                .add_marker(Arc::clone(&marker2));
        }
        "with polygons and infoWindows" => {
            map.add_polygon(Polygon::new(Points::Path(paris_points())))
                .add_polygon(Polygon {
                    info_window: Some(info_window("Polygon")),
                    ..Polygon::new(Points::Path(other_points()))
                });
        }
        "with all polygons removed with removeAllPolygons()" => {
            map.add_polygon(Polygon::new(Points::Path(paris_points())))
                .add_polygon(Polygon {
                    info_window: Some(info_window("Polygon")),
                    ..Polygon::new(Points::Path(other_points()))
                })
                .remove_all_polygons();
        }
        "with polylines and infoWindows" => {
            map.add_polyline(Polyline::new(paris_points()))
                .add_polyline(Polyline {
                    info_window: Some(info_window("Polygon")),
                    ..Polyline::new(other_points())
                });
        }
        "with all polylines removed with removeAllPolylines()" => {
            map.add_polyline(Polyline::new(paris_points()))
                .add_polyline(Polyline {
                    info_window: Some(info_window("Polyline")),
                    ..Polyline::new(other_points())
                })
                .remove_all_polylines();
        }
        "with circles and infoWindows" => {
            map.add_circle(circle(point(48.8566, 2.3522), 500.0))
                .add_circle(circle(point(1.1, 2.2), 1000.0));
        }
        "with all circles removed with removeAllCircles()" => {
            map.add_circle(circle(point(48.8566, 2.3522), 500.0))
                .add_circle(circle(point(1.1, 2.2), 1000.0))
                .remove_all_circles();
        }
        "with rectangles and infoWindows" => {
            map.add_rectangle(rectangle(point(48.8566, 2.3522), point(48.8566, 2.3522)))
                .add_rectangle(rectangle(point(1.1, 2.2), point(3.3, 4.4)));
        }
        "with all rectangles removed with removeAllRectangles()" => {
            map.add_rectangle(rectangle(point(48.8566, 2.3522), point(48.8566, 2.3522)))
                .add_rectangle(rectangle(point(1.1, 2.2), point(3.3, 4.4)))
                .remove_all_rectangles();
        }
        "with controls enabled" => {
            map.options(controls(true));
        }
        "without controls enabled" => {
            map.options(controls(false));
        }
        "with default map id" => {
            renderer = self::renderer(with_default_map_id());
        }
        "with default map id, when passing options (except the \"mapId\")" => {
            renderer = self::renderer(with_default_map_id());
            map.options(Arc::new(GoogleOptions::default()));
        }
        "with default map id overridden by option \"mapId\"" => {
            renderer = self::renderer(with_default_map_id());
            map.options(Arc::new(GoogleOptions {
                map_id: Some(PhpString::from("CustomMapId")),
                ..GoogleOptions::default()
            }));
        }
        "markers with icons" => {
            renderer = GoogleRenderer::new(
                StimulusHelper::new(None),
                Arc::new(UxIconRenderer::new(Some(Arc::new(SvgIconRenderer)))),
                GoogleRendererOptions::new("my_api_key"),
            );
            map.add_marker(Marker {
                title: Some(PhpString::from("Paris")),
                icon: Some(
                    Icon::url("https://cdn.jsdelivr.net/npm/bootstrap-icons@1.11.3/icons/geo-alt.svg")
                        .width(32)
                        .unwrap()
                        .height(32)
                        .unwrap(),
                ),
                ..Marker::new(point(48.8566, 2.3522))
            })
            .add_marker(Marker {
                title: Some(PhpString::from("Lyon")),
                icon: Some(Icon::ux("fa:map-marker").width(32).unwrap().height(32).unwrap()),
                ..Marker::new(point(45.7640, 4.8357))
            })
            .add_marker(Marker {
                title: Some(PhpString::from("Dijon")),
                icon: Some(Icon::svg(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\">...</svg>",
                )),
                ..Marker::new(point(45.8566, 2.3522))
            });
        }
        "with map extra data" => {
            map.extra(php_array!["foo" => "bar", "baz" => 42_i64]);
        }
        other => panic!("unknown case {other}"),
    }
    (renderer, map, attributes)
}

#[rstest]
#[case::simple_map_with_minimum_options("simple map, with minimum options")]
#[case::with_every_options("with every options")]
#[case::with_custom_attributes("with custom attributes")]
#[case::with_markers_and_infoWindows("with markers and infoWindows")]
#[case::with_all_markers_removed("with all markers removed")]
#[case::with_all_markers_removed_with_removeAllMarkers(
    "with all markers removed with removeAllMarkers()"
)]
#[case::with_marker_remove_and_new_ones_added("with marker remove and new ones added")]
#[case::with_polygons_and_infoWindows("with polygons and infoWindows")]
#[case::with_all_polygons_removed_with_removeAllPolygons(
    "with all polygons removed with removeAllPolygons()"
)]
#[case::with_polylines_and_infoWindows("with polylines and infoWindows")]
#[case::with_all_polylines_removed_with_removeAllPolylines(
    "with all polylines removed with removeAllPolylines()"
)]
#[case::with_circles_and_infoWindows("with circles and infoWindows")]
#[case::with_all_circles_removed_with_removeAllCircles(
    "with all circles removed with removeAllCircles()"
)]
#[case::with_rectangles_and_infoWindows("with rectangles and infoWindows")]
#[case::with_all_rectangles_removed_with_removeAllRectangles(
    "with all rectangles removed with removeAllRectangles()"
)]
#[case::with_controls_enabled("with controls enabled")]
#[case::without_controls_enabled("without controls enabled")]
#[case::with_default_map_id("with default map id")]
#[case::with_default_map_id_when_passing_options_except_the_mapId(
    "with default map id, when passing options (except the \"mapId\")"
)]
#[case::with_default_map_id_overridden_by_option_mapId(
    "with default map id overridden by option \"mapId\""
)]
#[case::markers_with_icons("markers with icons")]
#[case::with_map_extra_data("with map extra data")]
fn testRenderMap(#[case] name: &str) {
    let (renderer, mut map, attributes) = provide_test_render_map(name);
    let snapshot = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/snapshots")
        .join(format!(
            "GoogleRendererTest__testRenderMap with data set {}__1.txt",
            name.replace('"', "")
        ));

    renderer_test_case::test_render_map(&renderer, &mut map, &attributes, &snapshot);
}
