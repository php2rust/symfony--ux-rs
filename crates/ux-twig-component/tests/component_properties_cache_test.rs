//! tests/Integration/ComponentPropertiesCacheTest.php: names and
//! assertions are PHPUnit's. The pool is an `ArrayAdapter` the "kernels"
//! share, as they share the file cache of the `properties_cache`
//! environment.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/ComponentPropertiesCacheTest.php

use php_value::{Key, PhpArray, Value, php_array};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_cache::ArrayAdapter;

use crate::fixture_components::NS;
use crate::kernel::{component_properties, event_dispatcher, twig_with};

/// `ux.twig_component.component_properties`' warmer.
fn warm_up(pool: &ArrayAdapter) {
    component_properties(Some(pool.clone())).warmup().unwrap();
}

/// `$metadata[$class][...$path] = $value`.
fn with(array: &PhpArray, path: &[&str], value: Value) -> PhpArray {
    let mut array = array.clone();
    let [name, rest @ ..] = path else {
        panic!("an empty path");
    };
    let value = if rest.is_empty() {
        value
    } else {
        match array.get(&Key::from(*name)) {
            Some(Value::Array(inner)) => Value::Array(with(inner, rest, value)),
            other => panic!("{name}: {other:?}"),
        }
    };
    array.insert(*name, value);
    array
}

fn change_cached_metadata(pool: &ArrayAdapter) {
    let mut item = pool
        .get_item(b"ux.twig_component.component_properties")
        .unwrap();
    let Value::Array(metadata) = item.get() else {
        panic!("no metadata");
    };
    // Differs from what reflection finds, to tell the cached metadata apart
    item.set(Value::Array(with(
        &metadata,
        &[
            &format!("{NS}WithExposedVariables"),
            "properties",
            "prop1",
            "getter",
        ],
        Value::from("getProp2"),
    )));
    assert!(pool.save(&item));
}

fn render_component(pool: &ArrayAdapter) -> String {
    let twig = twig_with("properties_cache", &event_dispatcher(), Some(pool.clone()));
    let output = twig
        .render(
            b"render_component.html.twig",
            php_array!["name" => "with_exposed_variables", "data" => PhpArray::new()],
        )
        .unwrap();
    String::from_utf8(output).unwrap()
}

#[test]
fn testRendersWithTheWarmedMetadata() {
    let pool = ArrayAdapter::new();
    warm_up(&pool);
    change_cached_metadata(&pool);

    let output = render_component(&pool);

    assert!(output.contains("Prop1: prop2 value"), "{output}");
}

#[test]
fn testWarmupReplacesStaleMetadata() {
    let pool = ArrayAdapter::new();
    warm_up(&pool);
    change_cached_metadata(&pool);
    warm_up(&pool);

    let output = render_component(&pool);

    assert!(output.contains("Prop1: prop1 value"), "{output}");
}
