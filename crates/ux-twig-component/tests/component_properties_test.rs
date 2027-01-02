//! tests/Unit/ComponentPropertiesTest.php: names and assertions are
//! PHPUnit's.
//!
//! Upstream: symfony/ux-twig-component tests/Unit/ComponentPropertiesTest.php

use std::sync::LazyLock;

use php_value::reflection::{ClassInfo, MethodInfo, PropertyInfo, Visibility};
use php_value::{Key, PhpArray, PhpObject, Value, php_array};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use rstest::{fixture, rstest};
use symfony_cache::ArrayAdapter;
use symfony_cache::adapter::AdapterInterface;
use symfony_property_access::PropertyAccess;
use symfony_ux_twig_component::attribute::ComponentClass;
use symfony_ux_twig_component::attribute::expose_in_template::ExposeInTemplate;
use symfony_ux_twig_component::component_properties::ComponentProperties;
use twig::Error;

use crate::fixture_components::{Spec, no_init};

/// `ComponentWithPublicExposedProperties`. The property accessor looks for
/// a getter before the property, so "getter value" is the exposed one.
static COMPONENT_WITH_PUBLIC_EXPOSED_PROPERTIES: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("ComponentWithPublicExposedProperties")
                .property(
                    PropertyInfo::new("plain")
                        .typed("string")
                        .default_value(Value::from("plain value")),
                )
                .property(
                    PropertyInfo::new("nullable")
                        .typed("?string")
                        .default_value(Value::Null),
                )
                .property(
                    PropertyInfo::new("shadowed")
                        .typed("string")
                        .default_value(Value::from("property value")),
                )
                .method(MethodInfo::new("getShadowed").returns("string")),
        )
        .expose_property("plain", ExposeInTemplate::new())
        .expose_property("nullable", ExposeInTemplate::new())
        .expose_property("shadowed", ExposeInTemplate::named("aliased"))
    }),
    bodies: &[("getShadowed", |_, _| Ok(Value::from("getter value")))],
    init: no_init,
};

/// `ComponentWithUninitializedExposedProperty`.
static COMPONENT_WITH_UNINITIALIZED_EXPOSED_PROPERTY: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("ComponentWithUninitializedExposedProperty")
                .property(PropertyInfo::new("uninitialized").typed("string")),
        )
        .expose_property("uninitialized", ExposeInTemplate::new())
    }),
    bodies: &[],
    init: no_init,
};

const COMPONENT_WITH_EXPOSED_PROPERTY: &str = "ComponentWithExposedProperty";

/// `ComponentWithExposedProperty`.
static WITH_EXPOSED_PROPERTY: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new(COMPONENT_WITH_EXPOSED_PROPERTY)
                .property(
                    PropertyInfo::new("value")
                        .visibility(Visibility::Private)
                        .typed("string")
                        .default_value(Value::from("foo")),
                )
                .method(MethodInfo::new("getValue").returns("string")),
        )
        .expose_property("value", ExposeInTemplate::named("exposed"))
    }),
    bodies: &[("getValue", |o, _| Ok(o.get("value")))],
    init: no_init,
};

fn component_properties(cache: Option<&ArrayAdapter>) -> ComponentProperties {
    let class_metadata = if cache.is_some() {
        php_array![COMPONENT_WITH_EXPOSED_PROPERTY => Value::Null]
    } else {
        PhpArray::new()
    };
    ComponentProperties::new(
        Box::new(PropertyAccess::create_property_accessor()),
        [
            &COMPONENT_WITH_PUBLIC_EXPOSED_PROPERTIES,
            &COMPONENT_WITH_UNINITIALIZED_EXPOSED_PROPERTY,
            &WITH_EXPOSED_PROPERTY,
        ]
        .map(|spec| (*spec.class).clone())
        .to_vec(),
        &class_metadata,
        cache.map(|cache| Box::new(cache.clone()) as Box<dyn AdapterInterface>),
    )
    .unwrap()
}

/// `getProperties($component)`.
fn get(properties: &ComponentProperties, component: &'static Spec) -> Result<PhpArray, Error> {
    properties.get_properties(&component.create(), false)
}

fn save(cache: &ArrayAdapter, metadata: PhpArray) {
    let mut item = cache
        .get_item(b"ux.twig_component.component_properties")
        .unwrap();
    item.set(Value::Array(metadata));
    assert!(cache.save(&item));
}

/// A pool with metadata that differs from what reflection finds, to tell
/// the cached metadata apart.
#[fixture]
fn cache() -> ArrayAdapter {
    let cache = ArrayAdapter::new();
    save(
        &cache,
        php_array![COMPONENT_WITH_EXPOSED_PROPERTY => php_array![
            "properties" => php_array![
                "value" => php_array!["name" => "fromCache", "getter" => Value::Null],
            ],
            "methods" => PhpArray::new(),
        ]],
    );
    cache
}

#[rstest]
fn testUsesWarmedMetadata(cache: ArrayAdapter) {
    let properties = component_properties(Some(&cache));

    assert_eq!(
        php_array!["fromCache" => "foo"],
        get(&properties, &WITH_EXPOSED_PROPERTY).unwrap()
    );
}

#[test]
fn testLoadsMetadataOfClassesMissingFromTheCache() {
    let cache = ArrayAdapter::new();
    save(&cache, PhpArray::new());

    let properties = component_properties(Some(&cache));

    assert_eq!(
        php_array!["exposed" => "foo"],
        get(&properties, &WITH_EXPOSED_PROPERTY).unwrap()
    );
}

#[rstest]
fn testWarmupReplacesStaleMetadata(cache: ArrayAdapter) {
    let warmer = component_properties(Some(&cache));
    warmer.warmup().unwrap();
    let properties = component_properties(Some(&cache));

    assert_eq!(
        php_array!["exposed" => "foo"],
        get(&properties, &WITH_EXPOSED_PROPERTY).unwrap()
    );
}

#[test]
fn testPublicExposedPropertiesAreExposedWithTheirValue() {
    let exposed = get(
        &component_properties(None),
        &COMPONENT_WITH_PUBLIC_EXPOSED_PROPERTIES,
    )
    .unwrap();

    assert_eq!(
        vec![
            (Key::from("plain"), Value::from("plain value")),
            (Key::from("nullable"), Value::Null),
            (Key::from("aliased"), Value::from("getter value")),
        ],
        exposed
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn testUninitializedPublicExposedPropertyIsReportedByTheAccessor() {
    let e = get(
        &component_properties(None),
        &COMPONENT_WITH_UNINITIALIZED_EXPOSED_PROPERTY,
    )
    .unwrap_err();

    assert_eq!(
        "Symfony\\Component\\PropertyAccess\\Exception\\UninitializedPropertyException",
        e.class()
    );
    assert_eq!(
        "The property \"ComponentWithUninitializedExposedProperty::$uninitialized\" is not readable because it is typed \"string\". You should initialize it or declare a default value instead.",
        String::from_utf8_lossy(e.message())
    );
}

/// A component whose `properties()` gives its private properties by their
/// plain names, as Doctrine's objects do.
#[derive(Debug)]
struct PlainNames;

impl PhpObject for PlainNames {
    fn class(&self) -> &str {
        COMPONENT_WITH_EXPOSED_PROPERTY
    }

    fn properties(&self) -> PhpArray {
        php_array!["value" => "foo", "repository" => "private"]
    }

    fn public_properties(&self) -> PhpArray {
        php_array!["value" => "foo"]
    }
}

#[rstest]
fn testPrivatePropertiesAreNotGivenToTheTemplate() {
    let properties = component_properties(None);

    assert_eq!(
        php_array!["value" => "foo", "exposed" => "foo"],
        properties
            .get_properties(Value::new_object(PlainNames).as_object().unwrap(), true)
            .unwrap()
    );
}
