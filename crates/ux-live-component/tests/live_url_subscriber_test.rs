//! tests/Functional/EventListener/LiveUrlSubscriberTest.php: the
//! `X-Live-Url` header after a live action on
//! `ComponentWithUrlBoundProps` (path props through the router, query
//! props, aliases, objects, and a prop the serializer dehydrates).
//!
//! Upstream: symfony/ux-live-component tests/Functional/EventListener/LiveUrlSubscriberTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;

use crate::browser::Browser;
use crate::url_bound_props::new_address;

const CLASS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Functional\\EventListener\\LiveUrlSubscriberTest";

fn none() -> PhpArray {
    PhpArray::new()
}

fn path_prop_foo() -> PhpArray {
    php_array! { "pathProp" => "foo" }
}

fn path_prop_baz() -> PhpArray {
    php_array! { "pathProp" => "baz" }
}

fn path_prop_foo_string_prop_hello() -> PhpArray {
    php_array! { "pathProp" => "foo", "stringProp" => "hello" }
}

fn path_prop_with_alias_foo() -> PhpArray {
    php_array! { "pathPropWithAlias" => "foo" }
}

fn two_path_props() -> PhpArray {
    php_array! { "pathProp" => "foo", "pathPropWithAlias" => "alias" }
}

fn property_with_modifier_and_alias() -> PhpArray {
    php_array! { "propertyWithModifierAndAlias" => "test" }
}

/// `$address = new Address(); $address->address = '123 Main St';
/// $address->city = 'Anytown';`
fn address() -> Value {
    let address = new_address();
    let store = address.property_store().expect("property store");
    store.set("address", Value::from("123 Main St"));
    store.set("city", Value::from("Anytown"));
    Value::Object(address)
}

fn object_prop() -> PhpArray {
    php_array! { "objectProp" => address() }
}

fn object_prop_with_serializer_for_hydration() -> PhpArray {
    php_array! { "objectPropWithSerializerForHydration" => address() }
}

fn args(prop_name: &str, prop_value: Value) -> PhpArray {
    php_array! { "propName" => prop_name, "propValue" => prop_value }
}

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

/// `getTestData()`.
#[rstest]
#[case::missing_header(None, None, none, none())]
#[case::unknown_previous_location(Some("foo/bar"), Some("foo/bar"), none, none())]
#[case::invalid_previous_location_beginning_with_double_slashes(
    Some("//route_with_prop/foo?notAProp=search"),
    Some("//route_with_prop/foo?notAProp=search"),
    none,
    none()
)]
#[case::no_props_change(
    Some("/route_with_prop/foo"),
    Some("/route_with_prop/foo"),
    path_prop_foo,
    none()
)]
#[case::changes_in_prop(
    Some("/route_with_prop/foo"),
    Some("/route_with_prop/bar"),
    path_prop_foo,
    args("pathProp", Value::from("bar"))
)]
#[case::change_in_query(
    Some("/route_with_prop/foo"),
    Some("/route_with_prop/foo?stringProp=hello"),
    path_prop_foo,
    args("stringProp", Value::from("hello"))
)]
#[case::change_in_query_with_an_existing_query_that_is_not_a_live_prop(
    Some("/route_with_prop/foo?not-a-prop=value"),
    Some("/route_with_prop/foo?not-a-prop=value&stringProp=hello"),
    path_prop_foo,
    args("stringProp", Value::from("hello"))
)]
#[case::change_in_query_with_two_existing_query_one_live_prop_one_non_live_prop(
    Some("/route_with_prop/foo?not-a-prop=value&stringProp=hello"),
    Some("/route_with_prop/foo?not-a-prop=value&stringProp=bye"),
    path_prop_foo_string_prop_hello,
    args("stringProp", Value::from("bye"))
)]
#[case::changes_in_prop_alias(
    Some("/route_with_alias_prop/foo"),
    Some("/route_with_alias_prop/bar"),
    path_prop_with_alias_foo,
    args("pathPropWithAlias", Value::from("bar"))
)]
#[case::changes_in_prop_with_two_props(
    Some("/route_with_two_props/foo/alias"),
    Some("/route_with_two_props/bar/alias"),
    two_path_props,
    args("pathProp", Value::from("bar"))
)]
#[case::changes_in_prop_with_two_path_params_but_only_one_prop(
    Some("/route_with_two_path_params_but_one_prop/foo/30"),
    Some("/route_with_two_path_params_but_one_prop/bar/30"),
    path_prop_foo,
    args("pathProp", Value::from("bar"))
)]
#[case::changes_in_query_alias(
    Some("/"),
    Some("/?q=search+term"),
    none,
    args("boundPropWithAlias", Value::from("search term"))
)]
#[case::change_in_query_array(
    Some("/route_with_prop/foo"),
    Some("/route_with_prop/foo?arrayProp%5B0%5D=hello&arrayProp%5B1%5D=world"),
    path_prop_foo,
    args("arrayProp", list(&["hello", "world"]))
)]
#[case::change_in_query_array_and_alias(
    Some("/route_with_prop/foo"),
    Some("/route_with_prop/foo?arr_alias%5B0%5D=hello&arr_alias%5B1%5D=world"),
    path_prop_foo,
    args("arrayPropAlias", list(&["hello", "world"]))
)]
#[case::change_in_query_array_and_field_name(
    Some("/route_with_prop/foo"),
    Some("/route_with_prop/foo?arr_field_name%5B0%5D=hello&arr_field_name%5B1%5D=world"),
    path_prop_foo,
    args("arrayPropFieldName", list(&["hello", "world"]))
)]
#[case::changes_in_props_and_query(
    Some("/route_with_prop/foo"),
    Some("/route_with_prop/baz?q=foo+bar"),
    path_prop_baz,
    args("boundPropWithAlias", Value::from("foo bar"))
)]
#[case::with_an_object_in_query_keys_address_and_city_must_be_present(
    Some("/"),
    Some("/?objectProp%5Baddress%5D=123+Main+St&objectProp%5Bcity%5D=Anytown&q=search"),
    object_prop,
    args("boundPropWithAlias", Value::from("search"))
)]
#[case::with_an_object_in_query_with_use_serializer_for_hydration_keys_address_and_c_must_be_present(
    Some("/"),
    Some(
        "/?intProp=3&objectPropWithSerializerForHydration%5Baddress%5D=123+Main+St&objectPropWithSerializerForHydration%5Bc%5D=Anytown"
    ),
    object_prop_with_serializer_for_hydration,
    args("intProp", Value::from("3"))
)]
#[case::query_with_alias_p_and_modifier_prefix_by_alias(
    Some("/"),
    Some("/?alias_p=test"),
    property_with_modifier_and_alias,
    none()
)]
#[case::path_prop_rejected_by_the_route_requirements(
    Some("/route_with_prop/foo"),
    Some("/route_with_prop/foo"),
    path_prop_foo,
    args("pathProp", Value::from("not a word"))
)]
#[case::previous_location_only_matches_a_post_route(
    Some("/post_route_with_prop/foo"),
    Some("/post_route_with_prop/foo"),
    path_prop_foo,
    args("pathProp", Value::from("bar"))
)]
fn testNewLiveUrlAfterLiveAction(
    #[case] previous_location: Option<&str>,
    #[case] expected_location: Option<&str>,
    #[case] initial_component_data: fn() -> PhpArray,
    #[case] args: PhpArray,
) {
    let browser = Browser::new(CLASS);
    let component =
        browser.mount_component("component_with_url_bound_props", initial_component_data());
    let dehydrated = browser.dehydrate_component(&component);

    // 'headers' => ['X-Live-Url' => $previousLocation]: a null header is
    // not sent
    let mut server = PhpArray::new();
    if let Some(location) = previous_location {
        server.insert("HTTP_X_LIVE_URL", Value::from(location));
    }
    let url = if args.is_empty() {
        "/_components/component_with_url_bound_props"
    } else {
        "/_components/component_with_url_bound_props/updateLiveProp"
    };
    browser
        .throw_exceptions()
        .post_with_server(url, &dehydrated, Some(&args), server)
        .assert_successful()
        .assert_header_equals("X-Live-Url", expected_location);
}

/// Posts the props of a new `$name` component to `/_components/$name$action`
/// with the `X-Live-Url` header, and `server`'s other headers.
fn post_with_live_url(
    name: &str,
    action: &str,
    location: &str,
    server: &[(&str, &str)],
) -> Browser {
    let browser = Browser::new(CLASS);
    let props = browser.dehydrate_component(&browser.mount_component(name, none()));
    let mut headers = php_array! { "HTTP_X_LIVE_URL" => location };
    for (header, value) in server {
        headers.insert(*header, Value::from(*value));
    }
    browser.throw_exceptions().post_with_server(
        &format!("/_components/{name}{action}"),
        &props,
        None,
        headers,
    );
    browser
}

#[test]
fn testNoLiveUrlForComponentWithoutUrlProps() {
    post_with_live_url(
        "component2",
        "/increase",
        "/route_with_prop/foo?page=2",
        &[],
    )
    .assert_successful()
    .assert_header_equals("X-Live-Url", None);
}

#[test]
fn testNoLiveUrlWithAResponseThatIsNotARender() {
    post_with_live_url(
        "component_with_url_bound_props",
        "/plainResponse",
        "/route_with_prop/foo",
        &[],
    )
    .assert_successful()
    .assert_see("Not a render of the component.")
    .assert_header_equals("X-Live-Url", None);
}

#[test]
fn testNoLiveUrlWithRedirect() {
    post_with_live_url(
        "component2",
        "/redirect",
        "/route_with_prop/foo",
        &[
            ("HTTP_ACCEPT", "application/vnd.live-component+html"),
            ("HTTP_X_REQUESTED_WITH", "XMLHttpRequest"),
        ],
    )
    .assert_status(204)
    .assert_header_contains("X-Live-Redirect", "1")
    .assert_header_equals("X-Live-Url", None);
}

#[test]
fn testLiveUrlVariesWithTheUrlOfThePage() {
    post_with_live_url(
        "component_with_url_bound_props",
        "",
        "/route_with_prop/foo",
        &[],
    )
    .assert_successful()
    .assert_header_equals("X-Live-Url", Some("/route_with_prop/foo"))
    .assert_header_contains("Vary", "X-Live-Url");
}
