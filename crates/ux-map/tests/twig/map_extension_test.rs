//! Port of tests/Twig/MapExtensionTest.php.
//!
//! Upstream: symfony/ux-map tests/Twig/MapExtensionTest.php

use std::any::Any;
#[expect(
    clippy::disallowed_types,
    reason = "twig shares its environment (Rc), as PHP shares objects"
)]
use std::rc::Rc;

use php_value::{PhpArray, Value, php_array};
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_ux_map::Map;
use symfony_ux_map::point::Point;
use symfony_ux_map::twig::map_extension::{self, MapExtension};
use symfony_ux_map::twig::map_runtime::{self, MapRuntime};
use twig::Environment;
use twig_html_extra::runtime::html_attr_type;

use crate::renderer_double::{RETURNED, RendererDouble, expected_map};
use crate::support::assert_same;
use crate::test_kernel::{Booted, Which, call};

/// `self::getContainer()->get('twig')`, as an `Environment`.
#[expect(
    clippy::disallowed_types,
    reason = "twig shares its environment (Rc), as PHP shares objects"
)]
fn environment(test: &Booted) -> Rc<Environment> {
    let twig = test.get("twig");
    twig.as_object()
        .and_then(|object| object.downcast_ref::<EnvironmentObject>())
        .expect("a Twig\\Environment")
        .environment()
        .unwrap()
}

/// `new Map()->center(new Point(latitude: 5, longitude: 10))->zoom(4)`.
fn map() -> Map {
    let mut map = Map::default();
    map.center(Point::new(5.0, 10.0).unwrap())
        .zoom(4.0)
        .unwrap();
    map
}

/// `$twig->createTemplate($source)->render(['attributes' => $attributes])`.
fn render(test: &Booted, source: &str, attributes: PhpArray) -> Value {
    let twig = test.get("twig");
    let template = call(&twig, "createTemplate", &[Value::from(source)]).unwrap();
    let context = php_array!["attributes" => Value::Array(attributes)];
    call(&template, "render", &[Value::Array(context)]).unwrap()
}

#[test]
fn testExtensionIsRegistered() {
    let test = Booted::new(Which::Twig);
    let twig = environment(&test);

    assert!(twig.has_extension(map_extension::CLASS));
    let extension = twig.extension(map_extension::CLASS).unwrap();
    assert!(
        extension
            .as_any()
            .is_some_and(<dyn Any>::is::<MapExtension>)
    );
}

#[test]
fn testRuntimeIsRegistered() {
    let test = Booted::new(Which::Twig);
    let twig = environment(&test);

    assert!(twig.runtime_of::<MapRuntime>(map_runtime::CLASS).is_ok());
}

#[test]
fn testMapFunctionWithArray() {
    let attributes = php_array!["data-foo" => "bar"];
    let (renderer, value) = RendererDouble::new();
    let test = Booted::new(Which::Twig);
    test.set("test.ux_map.renderers", value);

    let output = render(
        &test,
        "{{ ux_map(center={lat: 5, lng: 10}, zoom=4, attributes=attributes) }}",
        attributes.clone(),
    );

    assert!(Value::from(RETURNED).identical(&output), "{output:?}");
    let calls = renderer.calls();
    assert_eq!(1, calls.len(), "expects(self::once())");
    assert_eq!(expected_map(&map()), calls[0].map);
    assert_same(&attributes, &calls[0].attributes);
}

#[test]
fn testMapFunctionResolvesAttributeValues() {
    let (renderer, value) = RendererDouble::new();
    let test = Booted::new(Which::Twig);
    test.set("test.ux_map.renderers", value);

    let output = render(
        &test,
        "{{ ux_map(center={lat: 5, lng: 10}, zoom=4, attributes=attributes) }}",
        php_array![
            "data-action" => html_attr_type(&Value::from("click->map#center"), b"sst").unwrap(),
            "class" => php_array!["a", "b"],
            "aria-expanded" => false,
            "data-open" => true,
            "hidden" => true,
            "gone" => Value::Null,
        ],
    );

    assert!(Value::from(RETURNED).identical(&output), "{output:?}");
    let calls = renderer.calls();
    assert_eq!(1, calls.len(), "expects(self::once())");
    assert_eq!(expected_map(&map()), calls[0].map);
    assert_same(
        &php_array![
            "data-action" => "click->map#center",
            "class" => "a b",
            "aria-expanded" => "false",
            "data-open" => "true",
            "hidden" => "",
            "gone" => false,
        ],
        &calls[0].attributes,
    );
}
