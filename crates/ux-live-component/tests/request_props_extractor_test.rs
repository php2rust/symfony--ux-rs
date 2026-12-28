//! Port of tests/Functional/Util/RequestPropsExtractorTest.php. The
//! hydrator and the metadata factory are built as the container builds
//! them, without the kernel; the component is the fixture
//! `ComponentWithUrlBoundProps` (`tests/url_bound_props.rs`).
//!
//! Upstream: symfony/ux-live-component tests/Functional/Util/RequestPropsExtractorTest.php
#![expect(
    clippy::disallowed_types,
    reason = "the services share the metadata factory and the hydrator (Rc), as the container does"
)]

use std::rc::Rc;

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_property_access::PropertyAccess;
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_type_info::type_resolver::TypeResolver;
use symfony_ux_live_component::live_component_hydrator::LiveComponentHydrator;
use symfony_ux_live_component::metadata::live_component_metadata::LiveComponentMetadata;
use symfony_ux_live_component::metadata::live_component_metadata_factory::{
    ComponentMetadataProvider, LiveComponentMetadataFactory,
};
use symfony_ux_live_component::util::request_props_extractor::RequestPropsExtractor;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use twig::runtime::escaper::EscaperRuntime;

use crate::url_bound_props::{
    ADDRESS, COMPONENT_WITH_URL_BOUND_PROPS, UrlBoundProps, declare, new_address, properties_of,
};

/// The component factory: `component_with_url_bound_props` only.
struct UrlBoundComponents;

impl ComponentMetadataProvider for UrlBoundComponents {
    fn metadata_for(&self, _name: &[u8]) -> Result<ComponentMetadata, twig::Error> {
        Ok(ComponentMetadata::new(php_array![
            "key" => "component_with_url_bound_props",
            "class" => COMPONENT_WITH_URL_BOUND_PROPS,
        ]))
    }
}

/// `$expected` with each object as its class and properties.
fn expected_of(expected: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in expected {
        array.insert(Key::from(*key), properties_of(value));
    }
    array
}

/// The `Address` of the "object value" case.
fn address(address: &str, city: &str) -> Value {
    let object = new_address();
    let store = object.property_store().unwrap();
    store.set("address", Value::from(address));
    store.set("city", Value::from(city));
    Value::Object(object)
}

#[rstest]
#[case::no_query_string("", vec![], vec![])]
// upstream expects null: assertEquals() finds null equal to the '' that
// the hydrator gives back for a string prop
#[case::empty_value_for_nullable_string("stringProp=", vec![("stringProp", Value::from(""))], vec![])]
#[case::string_value("stringProp=foo", vec![("stringProp", Value::from("foo"))], vec![])]
#[case::empty_value_for_nullable_int("intProp=", vec![("intProp", Value::Null)], vec![])]
#[case::int_value("intProp=42", vec![("intProp", Value::Int(42))], vec![])]
#[case::array_value(
    "arrayProp[]=foo&arrayProp[]=bar",
    vec![("arrayProp", Value::Array(php_array!["foo", "bar"]))],
    vec![]
)]
#[case::array_value_indexed(
    "arrayProp[1]=foo&arrayProp[0]=bar",
    vec![("arrayProp", Value::Array(php_array![1 => "foo", 0 => "bar"]))],
    vec![]
)]
#[case::not_bound_prop("unboundProp=foo", vec![], vec![])]
#[case::object_value(
    "objectProp[address]=foo&objectProp[city]=bar",
    vec![("objectProp", address("foo", "bar"))],
    vec![]
)]
#[case::invalid_scalar_value("stringProp[]=foo&stringProp[]=bar", vec![], vec![])]
#[case::invalid_array_value("arrayProp=foo", vec![], vec![])]
#[case::invalid_object_value("objectProp=foo", vec![], vec![])]
#[case::aliased_prop("q=foo", vec![("boundPropWithAlias", Value::from("foo"))], vec![])]
#[case::attribute_prop(
    "",
    vec![("stringProp", Value::from("foo"))],
    vec![("stringProp", "foo")]
)]
#[case::attribute_aliased_prop(
    "",
    vec![("boundPropWithAlias", Value::from("foo"))],
    vec![("q", "foo")]
)]
#[case::attribute_not_bound_prop("", vec![], vec![("unboundProp", "foo")])]
#[case::query_priority(
    "stringProp=foo",
    vec![("stringProp", Value::from("foo"))],
    vec![("stringProp", "bar")]
)]
#[case::path_priority_for_props_mapped_to_the_path(
    "pathProp=foo",
    vec![("pathProp", Value::from("bar"))],
    vec![("pathProp", "bar")]
)]
#[case::path_priority_for_aliased_props_mapped_to_the_path(
    "pathAlias=foo",
    vec![("pathPropWithAlias", Value::from("bar"))],
    vec![("pathAlias", "bar")]
)]
#[case::query_fallback_for_props_mapped_to_the_path(
    "pathProp=foo",
    vec![("pathProp", Value::from("foo"))],
    vec![]
)]
fn testExtractFromQueryString(
    #[case] query_string: &str,
    #[case] expected: Vec<(&str, Value)>,
    #[case] attributes: Vec<(&str, &str)>,
) {
    declare();
    let metadata_factory = Rc::new(LiveComponentMetadataFactory::new(
        Box::new(UrlBoundComponents),
        Box::new(ReflectionExtractor::default()),
        TypeResolver::create(None),
        None,
        PhpArray::new(),
    ));
    let hydrator = LiveComponentHydrator::new(
        Vec::new(),
        Box::new(PropertyAccess::create_property_accessor()),
        Rc::clone(&metadata_factory),
        None,
        b"secret",
        EscaperRuntime::new(b"UTF-8"),
    )
    .unwrap()
    .with_instantiator(ADDRESS, new_address);
    let extractor = RequestPropsExtractor::new(Rc::new(hydrator));

    // Request::create('/'.!empty($queryString) ? '?'.$queryString : '')
    // is always Request::create('?'.$queryString)
    let mut request = Request::create(format!("?{query_string}")).unwrap();
    let mut added = PhpArray::new();
    for (key, value) in attributes {
        added.insert(Key::from(key), Value::from(value));
    }
    request.attributes_mut().add(added);

    let metadata: LiveComponentMetadata = metadata_factory
        .get_metadata(b"component_with_url_bound_props")
        .unwrap();
    let component = UrlBoundProps::create();

    let data = extractor.extract(&request, &metadata, &component).unwrap();

    let mut actual = PhpArray::new();
    for (key, value) in data.iter() {
        actual.insert(key.clone(), properties_of(value));
    }
    assert_eq!(expected_of(&expected), actual);
}
