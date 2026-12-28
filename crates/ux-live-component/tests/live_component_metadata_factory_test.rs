//! Port of tests/Functional/Metadata/LiveComponentMetadataFactoryTest.php.
//! The test reads `createPropMetadatas()` of a fixture class: the factory
//! is built as the container builds `ux.live_component.metadata_factory`
//! (a property type extractor and `TypeResolver::create()`), without the
//! kernel.
//!
//! Upstream: symfony/ux-live-component tests/Functional/Metadata/LiveComponentMetadataFactoryTest.php

use php_value::PhpArray;
use rstest::{fixture, rstest};
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_type_info::type_resolver::TypeResolver;
use symfony_ux_live_component::metadata::live_component_metadata_factory::{
    ComponentMetadataProvider, LiveComponentMetadataFactory,
};
use symfony_ux_live_component::metadata::live_prop_metadata::LivePropMetadata;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;

use crate::url_bound_props::{alias, component_with_url_bound_props, declare};

/// The component factory, which `createPropMetadatas()` does not ask.
struct NoComponents;

impl ComponentMetadataProvider for NoComponents {
    fn metadata_for(&self, _name: &[u8]) -> Result<ComponentMetadata, twig::Error> {
        unreachable!("createPropMetadatas() does not ask the component factory")
    }
}

/// `self::getContainer()->get('ux.live_component.metadata_factory')`,
/// with the fixture classes declared.
#[fixture]
fn metadata_factory() -> LiveComponentMetadataFactory {
    declare();
    LiveComponentMetadataFactory::new(
        Box::new(NoComponents),
        Box::new(ReflectionExtractor::default()),
        TypeResolver::create(None),
        None,
        PhpArray::new(),
    )
}

#[rstest]
fn testQueryStringMapping(metadata_factory: LiveComponentMetadataFactory) {
    let class = component_with_url_bound_props();
    let props_metadata = metadata_factory.create_prop_metadatas(&class.info).unwrap();

    let prop = |name: &str| -> LivePropMetadata {
        props_metadata
            .iter()
            .find(|metadata| metadata.get_name() == name)
            .cloned()
            .unwrap_or_else(|| panic!("no metadata for {name}"))
    };

    assert!(prop("stringProp").url_mapping().is_some());
    assert!(prop("intProp").url_mapping().is_some());
    assert!(prop("arrayProp").url_mapping().is_some());
    assert!(prop("unboundProp").url_mapping().is_none());
    assert!(prop("objectProp").url_mapping().is_some());
    assert!(prop("propWithField1").url_mapping().is_some());
    assert!(prop("propWithField2").url_mapping().is_some());
    assert!(prop("maybeBoundProp").url_mapping().is_none());
    assert_eq!(Some(&alias("q")), prop("boundPropWithAlias").url_mapping());
    // assertNotNull($propsMetadataByName['boundPropWithCustomAlias'])
    prop("boundPropWithCustomAlias");
}
