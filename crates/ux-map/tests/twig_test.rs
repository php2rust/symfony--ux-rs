//! Port of tests/TwigTest.php.
//!
//! The test adds an `ArrayLoader` with the template `'test'` in front of
//! the `twig` service's loader; the port's templates are compiled ahead
//! (`build.rs`), so it gives the same source to `createTemplate()` and
//! renders that with the same context.
//!
//! Upstream: symfony/ux-map tests/TwigTest.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_ux_map::Map;
use symfony_ux_map::php::MapObject;

use crate::renderer_double::{RETURNED, RendererDouble, expected_map};
use crate::support::assert_same;
use crate::test_kernel::{Booted, Which, call};

#[test]
fn testRenderMap() {
    let map = Map::default();
    let attributes = php_array!["data-foo" => "bar"];
    let (renderer, value) = RendererDouble::new();

    let test = Booted::new(Which::Twig);
    test.set("test.ux_map.renderers", value);

    let twig = test.get("twig");
    let template = call(
        &twig,
        "createTemplate",
        &[Value::from("{{ ux_map(map, attributes) }}")],
    )
    .unwrap();
    let mut context = PhpArray::new();
    context.insert(Key::from("map"), MapObject::value(map.clone()));
    context.insert(Key::from("attributes"), Value::Array(attributes.clone()));
    let output = call(&template, "render", &[Value::Array(context)]).unwrap();

    assert!(Value::from(RETURNED).identical(&output), "{output:?}");
    let calls = renderer.calls();
    assert_eq!(1, calls.len(), "expects(self::once())");
    assert_eq!(expected_map(&map), calls[0].map);
    assert_same(&attributes, &calls[0].attributes);
}
