//! Port of tests/Twig/MapComponentTest.php.
//!
//! Upstream: symfony/ux-map tests/Twig/MapComponentTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_ux_map::Map;
use symfony_ux_map::php::MapObject;
use symfony_ux_map::point::Point;
use twig_html_extra::runtime::html_attr_type;

use crate::renderer_double::{RETURNED, RendererDouble, expected_map};
use crate::support::assert_same;
use crate::test_kernel::{Booted, Which, call};

/// `new Map()->center(new Point(latitude: 5, longitude: 10))->zoom(4)`.
fn map() -> Map {
    let mut map = Map::default();
    map.center(Point::new(5.0, 10.0).unwrap())
        .zoom(4.0)
        .unwrap();
    map
}

/// `$twig->createTemplate($source)->render($context)`.
fn render(test: &Booted, source: &str, context: PhpArray) -> Value {
    let twig = test.get("twig");
    let template = call(&twig, "createTemplate", &[Value::from(source)]).unwrap();
    call(&template, "render", &[Value::Array(context)]).unwrap()
}

#[test]
fn testRenderMapComponent() {
    let attributes = php_array!["data-foo" => "bar"];
    let (renderer, value) = RendererDouble::new();
    let test = Booted::new(Which::TwigComponent);
    test.set("test.ux_map.renderers", value);

    let output = render(
        &test,
        "<twig:ux:map center=\"{{ {lat: 5, lng: 10} }}\" zoom=\"4\" data-foo=\"bar\" />",
        php_array!["attributes" => Value::Array(attributes.clone())],
    );

    assert!(Value::from(RETURNED).identical(&output), "{output:?}");
    // `->with($map, $attributes)` without `->expects()`: each call.
    for call in renderer.calls() {
        assert_eq!(expected_map(&map()), call.map);
        assert_same(&attributes, &call.attributes);
    }
}

#[test]
fn testRenderMapComponentWithAMapInstanceAndTypedAttributes() {
    let (renderer, value) = RendererDouble::new();
    let test = Booted::new(Which::TwigComponent);
    test.set("test.ux_map.renderers", value);

    let output = render(
        &test,
        "<twig:ux:map :map=\"map\" {{ ...attributes }} />",
        php_array![
            "map" => MapObject::value(map()),
            "attributes" => php_array![
                "data-action" => html_attr_type(&Value::from("click->map#center"), b"sst").unwrap(),
            ],
        ],
    );

    assert!(Value::from(RETURNED).identical(&output), "{output:?}");
    let calls = renderer.calls();
    assert_eq!(1, calls.len(), "expects(self::once())");
    assert_eq!(expected_map(&map()), calls[0].map);
    assert_same(
        &php_array!["data-action" => "click->map#center"],
        &calls[0].attributes,
    );
}
