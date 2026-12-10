//! Port of tests/Functional/Metadata/LiveComponentMetadataFactoryTest.php.
//! The test reads `createPropMetadatas()` of a fixture class: the factory
//! is built as the container builds `ux.live_component.metadata_factory`
//! (a property type extractor and `TypeResolver::create()`), without the
//! kernel.
//!
//! Upstream: symfony/ux-live-component tests/Functional/Metadata/LiveComponentMetadataFactoryTest.php

use php_value::reflection::{ClassInfo, MethodInfo, PropertyInfo, Type as ReflectionType};
use rstest::{fixture, rstest};
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_type_info::class_table;
use symfony_type_info::type_resolver::TypeResolver;
use symfony_ux_live_component::attribute::LiveComponentClass;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs, Writable};
use symfony_ux_live_component::metadata::live_component_metadata_factory::{
    ComponentMetadataProvider, LiveComponentMetadataFactory, register_live_component_class,
};
use symfony_ux_live_component::metadata::live_prop_metadata::LivePropMetadata;
use symfony_ux_live_component::metadata::url_mapping::UrlMapping;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;

const COMPONENT_WITH_URL_BOUND_PROPS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\ComponentWithUrlBoundProps";
const ADDRESS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\Address";

/// The component factory, which `createPropMetadatas()` does not ask.
struct NoComponents;

impl ComponentMetadataProvider for NoComponents {
    fn metadata_for(&self, _name: &[u8]) -> Result<ComponentMetadata, twig::Error> {
        unreachable!("createPropMetadatas() does not ask the component factory")
    }
}

/// `?T`.
fn nullable(name: &str) -> ReflectionType {
    ReflectionType::Union(vec![
        ReflectionType::Named(name.to_owned()),
        ReflectionType::Named("null".to_owned()),
    ])
}

/// A public typed property of the fixture.
fn property(name: &str, ty: ReflectionType) -> PropertyInfo {
    let mut property = PropertyInfo::new(name);
    COMPONENT_WITH_URL_BOUND_PROPS.clone_into(&mut property.class);
    property.ty = Some(ty);
    property
}

/// `new LiveProp(...)`.
fn live_prop(args: LivePropArgs) -> LiveProp {
    LiveProp::new(args).unwrap()
}

/// `new LiveProp(url: $url)`.
fn url(url: UrlMapping) -> LivePropArgs {
    LivePropArgs {
        url: Some(url),
        ..LivePropArgs::default()
    }
}

/// `new UrlMapping(as: $as)`.
fn alias(alias: &str) -> UrlMapping {
    UrlMapping {
        as_: Some(alias.to_owned()),
        map_path: false,
    }
}

/// `new UrlMapping(mapPath: true)`.
fn path(alias: Option<&str>) -> UrlMapping {
    UrlMapping {
        as_: alias.map(str::to_owned),
        map_path: true,
    }
}

/// The fixture's live props: name, declared type and `#[LiveProp]`.
fn url_bound_props() -> Vec<(&'static str, ReflectionType, LivePropArgs)> {
    let string = || nullable("string");
    let array = || ReflectionType::Named("array".to_owned());
    vec![
        ("stringProp", string(), url(UrlMapping::default())),
        ("intProp", nullable("int"), url(UrlMapping::default())),
        ("arrayProp", array(), url(UrlMapping::default())),
        ("arrayPropAlias", array(), url(alias("arr_alias"))),
        (
            "arrayPropFieldName",
            array(),
            LivePropArgs {
                writable: Writable::Bool(true),
                field_name: Some("getArrayFieldName()".to_owned()),
                ..url(UrlMapping::default())
            },
        ),
        ("unboundProp", string(), LivePropArgs::default()),
        ("objectProp", nullable(ADDRESS), url(UrlMapping::default())),
        (
            "objectPropWithSerializerForHydration",
            nullable(ADDRESS),
            LivePropArgs {
                use_serializer_for_hydration: true,
                ..url(UrlMapping::default())
            },
        ),
        (
            "propWithField1",
            string(),
            LivePropArgs {
                field_name: Some("field1".to_owned()),
                ..url(UrlMapping::default())
            },
        ),
        (
            "propWithField2",
            string(),
            LivePropArgs {
                field_name: Some("getField2()".to_owned()),
                ..url(UrlMapping::default())
            },
        ),
        (
            "maybeBoundProp",
            string(),
            LivePropArgs {
                modifier: Some("modifyMaybeBoundProp".to_owned()),
                ..LivePropArgs::default()
            },
        ),
        (
            "maybeBoundPropInUrl",
            nullable("bool"),
            LivePropArgs::default(),
        ),
        (
            "propertyWithModifierAndAlias",
            string(),
            LivePropArgs {
                modifier: Some("modifyPropertyWithModifierAndAlias".to_owned()),
                ..url(alias("p"))
            },
        ),
        ("boundPropWithAlias", string(), url(alias("q"))),
        (
            "boundPropWithCustomAlias",
            string(),
            LivePropArgs {
                modifier: Some("modifyBoundPropWithCustomAlias".to_owned()),
                ..url(UrlMapping::default())
            },
        ),
        ("customAlias", string(), LivePropArgs::default()),
        (
            "pathProp",
            string(),
            LivePropArgs {
                writable: Writable::Bool(true),
                ..url(path(None))
            },
        ),
        (
            "pathPropWithAlias",
            string(),
            LivePropArgs {
                writable: Writable::Bool(true),
                ..url(path(Some("pathAlias")))
            },
        ),
        (
            "pathPropForAnotherController",
            string(),
            LivePropArgs {
                writable: Writable::Bool(true),
                ..url(path(None))
            },
        ),
    ]
}

/// tests/Fixtures/Component/ComponentWithUrlBoundProps.php.
fn component_with_url_bound_props() -> LiveComponentClass {
    let mut info = ClassInfo::new(COMPONENT_WITH_URL_BOUND_PROPS);
    for name in [
        "modifyPropertyWithModifierAndAlias",
        "getField2",
        "modifyMaybeBoundProp",
        "modifyBoundPropWithCustomAlias",
        "updateLiveProp",
        "getArrayFieldName",
        "__invoke",
    ] {
        info.methods.push(MethodInfo::new(name));
    }
    let mut class = LiveComponentClass::new(info);
    for (name, ty, args) in url_bound_props() {
        class.info.properties.push(property(name, ty));
        class = class.live_prop(name, live_prop(args));
    }
    class
}

/// `self::getContainer()->get('ux.live_component.metadata_factory')`,
/// with the fixture classes declared.
#[fixture]
fn metadata_factory() -> LiveComponentMetadataFactory {
    let class = component_with_url_bound_props();
    class_table::declare_class(ClassInfo::new(ADDRESS));
    class_table::declare_class(class.info.clone());
    register_live_component_class(class);
    LiveComponentMetadataFactory::new(
        Box::new(NoComponents),
        Box::new(ReflectionExtractor::default()),
        TypeResolver::create(None),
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
