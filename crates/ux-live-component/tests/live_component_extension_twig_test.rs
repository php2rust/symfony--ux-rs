//! tests/Integration/Twig/LiveComponentExtensionTest.php: the `twig`
//! service of a booted test kernel renders `live_action()`. The
//! templates `createTemplate()` gets are compiled by `build.rs`
//! (`tests/fixtures/create_template.json`).
//!
//! Upstream: symfony/ux-live-component tests/Integration/Twig/LiveComponentExtensionTest.php

use php_date::DateTimeImmutable;
use php_date::object::DateTime;
use php_value::{PhpArray, PhpString, Thrown, Value};
use rstest::rstest;
use symfony_dependency_injection::container_interface::InvalidBehavior;

use crate::test_kernel::{kernel_test_case, one_at_a_time};

const CLASS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Integration\\Twig\\LiveComponentExtensionTest";

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let Value::Object(object) = object else {
        panic!("{method}() on {}", object.debug_type());
    };
    object.call_method(method, arguments).expect("method")
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s: PhpString| s.to_string_lossy().into_owned())
}

/// `self::getContainer()->get('twig')`, given to `f`.
fn with_twig<R>(f: impl FnOnce(&Value) -> R) -> R {
    let _one = one_at_a_time();
    let test = kernel_test_case(CLASS);
    let twig = test
        .with_test_container(|container| container.get("twig", InvalidBehavior::Exception))
        .unwrap()
        .expect("twig");
    let result = f(&twig);
    test.tear_down().unwrap();
    result
}

#[rstest]
#[case::printed_in_an_HTML_tag(
    "<button {{ live_action('save', {name: 'a\"b'}) }}>",
    "<button data-action=\"live#action\" data-live-name-param=\"a&quot;b\" data-live-action-param=\"save\">"
)]
#[case::concatenated_with_a_string(
    "{{ ('data-controller=\"foo\" ' ~ live_action('save'))|raw }}",
    "data-controller=\"foo\" data-action=\"live#action\" data-live-action-param=\"save\""
)]
#[case::spread_into_a_component_tag(
    "<twig:input_component {{ ...live_action('save', {id: 5}, {debounce: 300}) }} />",
    "<input data-action=\"live#action\" data-live-id-param=\"5\" data-live-action-param=\"debounce(300)|save\" />"
)]
#[case::spread_into_a_component_tag_with_an_event_and_a_value_to_escape(
    "<twig:input_component {{ ...live_action('save', {name: 'a\"b'}, [], 'keydown.esc') }} />",
    "<input data-action=\"keydown.esc-&gt;live#action\" data-live-name-param=\"a&quot;b\" data-live-action-param=\"save\" />"
)]
#[case::combined_with_another_Stimulus_helper(
    "<div {{ live_action('save')|stimulus_controller('foo') }}>",
    "<div data-controller=\"foo\" data-action=\"live#action\" data-live-action-param=\"save\">"
)]
fn testRenderLiveAction(#[case] source: &str, #[case] expected: &str) {
    let rendered = with_twig(|twig| {
        let template = call(twig, "createTemplate", &[Value::from(source)])?;
        call(&template, "render", &[]).map(|output| text(&output))
    })
    .unwrap();

    assert_eq!(expected, rendered.trim());
}

#[test]
fn testGetComponentUrlWithClassName() {
    let mut context = PhpArray::new();
    context.insert(
        "name",
        Value::from("Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\Component2"),
    );
    let rendered = with_twig(|twig| {
        let source = Value::from("{{ component_url(name) }}");
        let template = call(twig, "createTemplate", &[source])?;
        call(&template, "render", &[Value::Array(context)]).map(|output| text(&output))
    })
    .unwrap();

    assert!(
        rendered.starts_with("/_components/component2?props="),
        "{rendered}"
    );
}

#[test]
fn testGetComponentUrl() {
    // Upstream's `new \DateTime('2022-10-06-0')`: midnight at offset
    // -0. php2rust-date does not parse the `-0` zone yet; this is the
    // same instant and offset.
    let date = DateTimeImmutable::new("2022-10-06T00:00:00+00:00", None).expect("date");
    let mut context = PhpArray::new();
    context.insert("date", DateTime::object(date));

    let rendered = with_twig(|twig| {
        call(
            twig,
            "render",
            &[
                Value::from("component_url.html.twig"),
                Value::Array(context),
            ],
        )
        .map(|output| text(&output))
    })
    .unwrap();

    assert!(
        rendered.contains("/_components/component1?props=%7B%22prop1%22:null,%22prop2%22:%222022-10-06T00:00:00%2B00:00%22,%22prop3%22:null,"),
        "{rendered}"
    );
    assert!(rendered.contains("/alt/alternate_route?"), "{rendered}");
    assert!(
        rendered.contains("http://localhost/_components/with_absolute_url?"),
        "{rendered}"
    );
}
