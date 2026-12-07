//! tests/Dto/StimulusAttributesTest.php: names and assertions are
//! PHPUnit's; the data provider's cases are `#[case]`s.
//!
//! Upstream: symfony/stimulus-bundle tests/Dto/StimulusAttributesTest.php

use php_value::{PhpArray, PhpObject, Value};
use rstest::{fixture, rstest};
use symfony_stimulus_bundle::dto::stimulus_attributes::StimulusAttributes;
use twig::Environment;

use crate::{array, bare_twig, strings};

/// `setUp()`.
#[fixture]
fn stimulus_attributes(bare_twig: Environment) -> StimulusAttributes {
    StimulusAttributes::new(&bare_twig)
}

fn none() -> PhpArray {
    PhpArray::new()
}

/// `(string) $this->stimulusAttributes`.
fn string(attributes: &StimulusAttributes) -> String {
    String::from_utf8(attributes.render().unwrap().as_bytes().to_vec()).unwrap()
}

#[rstest]
fn testAddAction(stimulus_attributes: StimulusAttributes) {
    stimulus_attributes
        .add_action(b"foo", b"bar", Some(b"baz"), &strings(&[("qux", "\"")]))
        .unwrap();
    let attributes_html = string(&stimulus_attributes);
    assert_eq!(
        "data-action=\"baz->foo#bar\" data-foo-qux-param=\"&quot;\"",
        attributes_html
    );
}

#[rstest]
fn testAddActionToArrayNoEscapingAttributeValues(stimulus_attributes: StimulusAttributes) {
    stimulus_attributes
        .add_action(b"foo", b"bar", Some(b"baz"), &strings(&[("qux", "\"")]))
        .unwrap();
    let attributes_array = stimulus_attributes.to_array().unwrap();
    assert_eq!(
        strings(&[
            ("data-action", "baz->foo#bar"),
            ("data-foo-qux-param", "\"")
        ]),
        attributes_array
    );
}

#[rstest]
fn testAddActionWithMultiple(stimulus_attributes: StimulusAttributes) {
    stimulus_attributes
        .add_action(b"my-controller", b"onClick", None, &none())
        .unwrap();
    assert_eq!(
        "data-action=\"my-controller#onClick\"",
        string(&stimulus_attributes)
    );
    assert_eq!(
        strings(&[("data-action", "my-controller#onClick")]),
        stimulus_attributes.to_array().unwrap()
    );

    stimulus_attributes
        .add_action(b"second-controller", b"onClick", Some(b"click"), &none())
        .unwrap();
    assert_eq!(
        "data-action=\"my-controller#onClick click->second-controller#onClick\"",
        string(&stimulus_attributes)
    );
}

#[rstest]
fn testAddControllerToStringEscapingAttributeValues(stimulus_attributes: StimulusAttributes) {
    stimulus_attributes
        .add_controller(
            b"foo",
            &strings(&[("bar", "\"")]),
            &strings(&[("baz", "\"")]),
            &none(),
        )
        .unwrap();
    let attributes_html = string(&stimulus_attributes);
    assert_eq!(
        "data-controller=\"foo\" data-foo-bar-value=\"&quot;\" data-foo-baz-class=\"&quot;\"",
        attributes_html
    );
}

#[rstest]
fn testAddControllerToArrayNoEscapingAttributeValues(stimulus_attributes: StimulusAttributes) {
    stimulus_attributes
        .add_controller(
            b"foo",
            &strings(&[("bar", "\"")]),
            &strings(&[("baz", "\"")]),
            &none(),
        )
        .unwrap();
    let attributes_array = stimulus_attributes.to_array().unwrap();
    assert_eq!(
        strings(&[
            ("data-controller", "foo"),
            ("data-foo-bar-value", "\""),
            ("data-foo-baz-class", "\""),
        ]),
        attributes_array
    );
}

#[rstest]
fn testAddControllerNormalizesControllerName(stimulus_attributes: StimulusAttributes) {
    stimulus_attributes
        .add_controller(
            b"@symfony/ux-dropzone/dropzone",
            &array(vec![("my\"Key\"", Value::Bool(true))]),
            &strings(&[("second\"Key\"", "loading")]),
            &none(),
        )
        .unwrap();

    assert_eq!(
        "data-controller=\"symfony--ux-dropzone--dropzone\" data-symfony--ux-dropzone--dropzone-my-key-value=\"true\" data-symfony--ux-dropzone--dropzone-second-key-class=\"loading\"",
        string(&stimulus_attributes)
    );
    assert_eq!(
        strings(&[
            ("data-controller", "symfony--ux-dropzone--dropzone"),
            ("data-symfony--ux-dropzone--dropzone-my-key-value", "true"),
            (
                "data-symfony--ux-dropzone--dropzone-second-key-class",
                "loading"
            ),
        ]),
        stimulus_attributes.to_array().unwrap()
    );

    stimulus_attributes
        .add_controller(
            b"my-controller",
            &strings(&[("myValue", "scalar-value")]),
            &none(),
            &none(),
        )
        .unwrap();
    assert_eq!(
        "data-controller=\"symfony--ux-dropzone--dropzone my-controller\" data-symfony--ux-dropzone--dropzone-my-key-value=\"true\" data-symfony--ux-dropzone--dropzone-second-key-class=\"loading\" data-my-controller-my-value-value=\"scalar-value\"",
        string(&stimulus_attributes)
    );
}

#[rstest]
fn testAddTargetToStringEscapingAttributeValues(stimulus_attributes: StimulusAttributes) {
    stimulus_attributes.add_target(b"foo", Some(b"\"")).unwrap();
    let attributes_html = string(&stimulus_attributes);
    assert_eq!("data-foo-target=\"&quot;\"", attributes_html);
}

#[rstest]
fn testAddTargetToArrayNoEscapingAttributeValues(stimulus_attributes: StimulusAttributes) {
    stimulus_attributes.add_target(b"foo", Some(b"\"")).unwrap();
    let attributes_array = stimulus_attributes.to_array().unwrap();
    assert_eq!(strings(&[("data-foo-target", "\"")]), attributes_array);
}

#[rstest]
fn testAddTargetWithMultiple(stimulus_attributes: StimulusAttributes) {
    stimulus_attributes
        .add_target(b"my-controller", Some(b"myTarget"))
        .unwrap();
    assert_eq!(
        "data-my-controller-target=\"myTarget\"",
        string(&stimulus_attributes)
    );
    assert_eq!(
        strings(&[("data-my-controller-target", "myTarget")]),
        stimulus_attributes.to_array().unwrap()
    );

    stimulus_attributes
        .add_target(b"second-controller", Some(b"secondTarget"))
        .unwrap();
    assert_eq!(
        "data-my-controller-target=\"myTarget\" data-second-controller-target=\"secondTarget\"",
        string(&stimulus_attributes)
    );
}

#[rstest]
fn testAddMultipleTargetsAtOnce(stimulus_attributes: StimulusAttributes) {
    stimulus_attributes
        .add_target(b"my-controller", Some(b"myTarget myOtherTarget"))
        .unwrap();
    assert_eq!(
        "data-my-controller-target=\"myTarget myOtherTarget\"",
        string(&stimulus_attributes)
    );
    assert_eq!(
        strings(&[("data-my-controller-target", "myTarget myOtherTarget")]),
        stimulus_attributes.to_array().unwrap()
    );
}

#[rstest]
fn testIsTraversable(stimulus_attributes: StimulusAttributes) {
    stimulus_attributes
        .add_controller(b"foo", &strings(&[("bar", "baz")]), &none(), &none())
        .unwrap();
    // iterator_to_array()
    let actual_attributes: Vec<(Value, Value)> = stimulus_attributes.traverse().unwrap().unwrap();
    assert_eq!(
        vec![
            (Value::from("data-controller"), Value::from("foo")),
            (Value::from("data-foo-bar-value"), Value::from("baz")),
        ],
        actual_attributes
    );
}

#[rstest]
fn testAddAttribute(stimulus_attributes: StimulusAttributes) {
    stimulus_attributes
        .add_attribute(b"foo", b"bar baz")
        .unwrap();
    assert_eq!("foo=\"bar baz\"", string(&stimulus_attributes));
    assert_eq!(
        strings(&[("foo", "bar baz")]),
        stimulus_attributes.to_array().unwrap()
    );
}

/// `provideAddComplexActionData()`: basic datasets, datasets from
/// <https://github.com/hotwired/stimulus>, and extended datasets.
#[rstest]
#[case::foo_bar("foo", "bar", None, "foo#bar")]
#[case::baz_foo_bar("foo", "bar", Some("baz"), "baz->foo#bar")]
#[case::keydown_esc_document_a_log(
    "a",
    "log",
    Some("keydown.esc@document"),
    "keydown.esc@document->a#log"
)]
#[case::keydown_enter_a_log("a", "log", Some("keydown.enter"), "keydown.enter->a#log")]
#[case::keydown_shift_a_a_log("a", "log", Some("keydown.shift+a"), "keydown.shift+a->a#log")]
#[case::keydown_window_c_log("c", "log", Some("keydown@window"), "keydown@window->c#log")]
#[case::click_c_log_once("c", "log:once", Some("click"), "click->c#log:once")]
#[case::vue_mount_foo_bar_passive(
    "foo",
    "bar:passive",
    Some("vue:mount"),
    "vue:mount->foo#bar:passive"
)]
#[case::foo_controller_1_baz_bar_controller_2_log(
    "@bar/controller_2",
    "log",
    Some("@foo/controller_1:baz"),
    "foo--controller-1:baz->bar--controller-2#log"
)]
#[case::foo_controller_1_baz_document_bar_controller_2_log_capture(
    "@bar/controller_2",
    "log:capture",
    Some("@foo/controller_1:baz@document"),
    "foo--controller-1:baz@document->bar--controller-2#log:capture"
)]
fn testAddComplexAction(
    stimulus_attributes: StimulusAttributes,
    #[case] controller_name: &str,
    #[case] action_name: &str,
    #[case] event_name: Option<&str>,
    #[case] expected_action: &str,
) {
    stimulus_attributes
        .add_action(
            controller_name.as_bytes(),
            action_name.as_bytes(),
            event_name.map(str::as_bytes),
            &none(),
        )
        .unwrap();
    let attributes_html = string(&stimulus_attributes);
    assert_eq!(
        format!("data-action=\"{expected_action}\""),
        attributes_html
    );
}
