//! Port of tests/Integration/Metadata/LiveComponentMetadataFactoryTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Integration/Metadata/LiveComponentMetadataFactoryTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "the test keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]
#![expect(
    clippy::disallowed_types,
    reason = "the cache pool is shared as Arc, as PHP shares it"
)]

use std::sync::{Arc, MutexGuard};

use php_value::{PhpArray, Value};
use symfony_cache::ArrayAdapter;
use symfony_cache::array_adapter::StoredValue;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_framework_bundle::test::kernel_test_case::KernelTestCase;
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_property_info::{Context, PropertyTypeExtractor};
use symfony_type_info::type_resolver::TypeResolver;
use symfony_type_info::{Exception, Type};
use symfony_ux_live_component::metadata::live_component_metadata_factory::LiveComponentMetadataFactory;
use symfony_ux_twig_component::dependency_injection::service_objects::component_factory_of;

use crate::live_fixtures::{class_with, live_prop};
use crate::test_kernel::{Hooks, kernel_test_case, one_at_a_time};

const CLASS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Integration\\Metadata\\LiveComponentMetadataFactoryTest";
const COMPONENT1: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\Component1";

/// The mock of which no method may be called.
struct NeverAsked;

impl PropertyTypeExtractor for NeverAsked {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        _context: &Context,
    ) -> Result<Option<Type>, Exception> {
        panic!("the type of {class}::${property} was asked")
    }
}

struct Case {
    kernel_test: KernelTestCase<Hooks>,
    _one: MutexGuard<'static, ()>,
}

impl Case {
    fn new() -> Self {
        let one = one_at_a_time();
        Self {
            kernel_test: kernel_test_case(CLASS),
            _one: one,
        }
    }

    /// `createFactory($cache, $propertyTypeExtractor)`.
    fn create_factory(
        &self,
        cache: &Arc<ArrayAdapter>,
        property_type_extractor: Option<Box<dyn PropertyTypeExtractor>>,
    ) -> LiveComponentMetadataFactory {
        let component_factory = self
            .kernel_test
            .with_test_container(|container| {
                container.get(
                    "ux.twig_component.component_factory",
                    InvalidBehavior::Exception,
                )
            })
            .unwrap()
            .expect("the component factory");
        LiveComponentMetadataFactory::new(
            Box::new(component_factory_of(&component_factory).unwrap()),
            property_type_extractor.unwrap_or_else(|| Box::new(ReflectionExtractor::default())),
            TypeResolver::create(None),
            Some(Arc::clone(cache) as _),
            PhpArray::new(),
        )
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = self.kernel_test.tear_down();
    }
}

/// `propNames($factory->getMetadata('component1')->getAllLivePropsMetadata(null))`.
fn prop_names(factory: &LiveComponentMetadataFactory) -> Vec<String> {
    factory
        .get_metadata(b"component1")
        .unwrap()
        .get_all_live_props_metadata(None)
        .unwrap()
        .iter()
        .map(|metadata| metadata.get_name().to_owned())
        .collect()
}

/// `array_filter($cache->getValues())`.
fn values(cache: &ArrayAdapter) -> usize {
    cache
        .get_values(false)
        .iter()
        .filter(|(_, value)| !matches!(value, StoredValue::Miss))
        .count()
}

#[test]
fn testReadsTheLivePropsWrittenAtWarmup() {
    let test = Case::new();
    let cache = Arc::new(ArrayAdapter::new());
    test.create_factory(&cache, None)
        .warm_up(&[COMPONENT1.to_owned()])
        .unwrap();
    let factory = test.create_factory(&cache, Some(Box::new(NeverAsked)));

    assert_eq!(["prop1", "prop2", "prop3"], *prop_names(&factory));
}

#[test]
fn testFindsTheLivePropsOfAClassThatWasNotWarmedUp() {
    let test = Case::new();
    let cache = Arc::new(ArrayAdapter::new());
    let factory = test.create_factory(&cache, None);

    assert_eq!(["prop1", "prop2", "prop3"], *prop_names(&factory));
    assert_eq!(0, values(&cache));
}

#[test]
fn testWarmUpSkipsAComponentWithInvalidLiveProps() {
    let test = Case::new();
    let cache = Arc::new(ArrayAdapter::new());
    let invalid_component = "class@anonymous/unionProp";
    let props = vec![(
        "unionProp",
        "int|string",
        Value::Int(0),
        live_prop(<_>::default()),
    )];
    class_with(invalid_component, props);
    let factory = test.create_factory(&cache, None);

    factory
        .warm_up(&[invalid_component.to_owned(), COMPONENT1.to_owned()])
        .unwrap();

    assert_eq!(1, values(&cache));
}
