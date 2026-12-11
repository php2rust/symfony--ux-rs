//! tests/Functional/EventListener/RequestInitializerSubscriberTest.php:
//! `ComponentWithUrlBoundProps` takes its url-bound props from the query
//! string on its first render.
//!
//! Upstream: symfony/ux-live-component tests/Functional/EventListener/RequestInitializerSubscriberTest.php

use crate::browser::Browser;

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Functional\\EventListener\\RequestInitializerSubscriberTest";

#[test]
fn testQueryStringPropsInitialization() {
    let query_string = concat!(
        "?",
        "stringProp=foo",
        "&intProp=42",
        "&arrayProp[]=foo&arrayProp[]=bar",
        "&unboundProp=unbound",
        "&objectProp[address]=foo&objectProp[city]=bar",
        "&field1=foo",
        "&field2=foo",
        "&maybeBoundProp=foo",
        "&q=foo",
        "&customAlias=foo",
    );
    let browser = Browser::new(CLASS);
    browser
        .visit(&format!(
            "/render-template/render_component_with_url_bound_props{query_string}"
        ))
        .assert_successful()
        .assert_contains("StringProp: foo")
        .assert_contains("IntProp: 42")
        .assert_contains("ArrayProp: foo,bar")
        .assert_contains("UnboundProp:")
        .assert_contains("ObjectProp: address: foo city: bar")
        .assert_contains("PropWithField1: foo")
        .assert_contains("PropWithField2: foo")
        .assert_contains("MaybeBoundProp: foo")
        .assert_contains("BoundPropWithAlias: foo")
        .assert_contains("BoundPropWithCustomAlias: foo");
}
