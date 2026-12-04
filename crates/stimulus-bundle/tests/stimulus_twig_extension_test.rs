//! tests/Twig/StimulusTwigExtensionTest.php: names and assertions are
//! PHPUnit's; the data providers' cases are `#[case]`s. Upstream's
//! `setUp()` boots a kernel only to get its Twig environment; the tests
//! use a new environment instead.
//!
//! Upstream: symfony/stimulus-bundle tests/Twig/StimulusTwigExtensionTest.php

use php_value::{PhpArray, Value};
use rstest::{fixture, rstest};
use symfony_stimulus_bundle::dto::stimulus_attributes::StimulusAttributes;
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use symfony_stimulus_bundle::twig::stimulus_twig_extension::StimulusTwigExtension;
use twig::Environment;

use crate::{array, bare_twig, strings};

/// `new StimulusTwigExtension(new StimulusHelper($this->twig))`.
#[fixture]
fn extension(bare_twig: Environment) -> StimulusTwigExtension {
    StimulusTwigExtension::new(StimulusHelper::new(Some(&bare_twig)))
}

fn none() -> PhpArray {
    PhpArray::new()
}

/// `(string) $dto`.
fn string(dto: &StimulusAttributes) -> String {
    String::from_utf8(dto.render().unwrap().as_bytes().to_vec()).unwrap()
}

/// `provideRenderStimulusController()`.
#[rstest]
#[case::normalize_names(
    "@symfony/ux-dropzone/dropzone",
    array(vec![("my\"Key\"", Value::Bool(true))]),
    strings(&[("second\"Key\"", "loading")]),
    strings(&[("other", ".test")]),
    "data-controller=\"symfony--ux-dropzone--dropzone\" data-symfony--ux-dropzone--dropzone-my-key-value=\"true\" data-symfony--ux-dropzone--dropzone-second-key-class=\"loading\" data-symfony--ux-dropzone--dropzone-other-outlet=\".test\"",
    strings(&[
        ("data-controller", "symfony--ux-dropzone--dropzone"),
        ("data-symfony--ux-dropzone--dropzone-my-key-value", "true"),
        ("data-symfony--ux-dropzone--dropzone-second-key-class", "loading"),
        ("data-symfony--ux-dropzone--dropzone-other-outlet", ".test"),
    ]),
)]
#[case::short_single_controller_no_data(
    "my-controller",
    none(),
    none(),
    none(),
    "data-controller=\"my-controller\"",
    strings(&[("data-controller", "my-controller")]),
)]
#[case::short_single_controller_with_data(
    "my-controller",
    strings(&[("myValue", "scalar-value")]),
    none(),
    none(),
    "data-controller=\"my-controller\" data-my-controller-my-value-value=\"scalar-value\"",
    strings(&[("data-controller", "my-controller"), ("data-my-controller-my-value-value", "scalar-value")]),
)]
#[case::false_attribute_value_renders_false(
    "false-controller",
    array(vec![("isEnabled", Value::Bool(false))]),
    none(),
    none(),
    "data-controller=\"false-controller\" data-false-controller-is-enabled-value=\"false\"",
    strings(&[("data-controller", "false-controller"), ("data-false-controller-is-enabled-value", "false")]),
)]
#[case::true_attribute_value_renders_true(
    "true-controller",
    array(vec![("isEnabled", Value::Bool(true))]),
    none(),
    none(),
    "data-controller=\"true-controller\" data-true-controller-is-enabled-value=\"true\"",
    strings(&[("data-controller", "true-controller"), ("data-true-controller-is-enabled-value", "true")]),
)]
#[case::null_attribute_value_does_not_render(
    "null-controller",
    array(vec![("firstName", Value::Null)]),
    none(),
    none(),
    "data-controller=\"null-controller\"",
    strings(&[("data-controller", "null-controller")]),
)]
#[case::short_single_controller_no_data_with_class(
    "my-controller",
    none(),
    strings(&[("loading", "spinner")]),
    none(),
    "data-controller=\"my-controller\" data-my-controller-loading-class=\"spinner\"",
    strings(&[("data-controller", "my-controller"), ("data-my-controller-loading-class", "spinner")]),
)]
#[case::short_single_controller_no_data_with_outlet(
    "my-controller",
    none(),
    none(),
    strings(&[("other-controller", ".target")]),
    "data-controller=\"my-controller\" data-my-controller-other-controller-outlet=\".target\"",
    strings(&[("data-controller", "my-controller"), ("data-my-controller-other-controller-outlet", ".target")]),
)]
#[case::short_single_controller_no_data_with_namespaced_outlet(
    "my-controller",
    none(),
    none(),
    strings(&[("namespaced--other-controller", ".target")]),
    "data-controller=\"my-controller\" data-my-controller-namespaced--other-controller-outlet=\".target\"",
    strings(&[("data-controller", "my-controller"), ("data-my-controller-namespaced--other-controller-outlet", ".target")]),
)]
fn testRenderStimulusController(
    extension: StimulusTwigExtension,
    #[case] controller_name: &str,
    #[case] controller_values: PhpArray,
    #[case] controller_classes: PhpArray,
    #[case] controller_outlets: PhpArray,
    #[case] expected_string: &str,
    #[case] expected_array: PhpArray,
) {
    let dto = extension
        .render_stimulus_controller(
            controller_name.as_bytes(),
            &controller_values,
            &controller_classes,
            &controller_outlets,
        )
        .unwrap();
    assert_eq!(expected_string, string(&dto));
    assert_eq!(expected_array, dto.to_array().unwrap());
}

#[rstest]
fn testAppendStimulusController(extension: StimulusTwigExtension) {
    let dto = extension
        .render_stimulus_controller(
            b"my-controller",
            &strings(&[("myValue", "scalar-value")]),
            &none(),
            &none(),
        )
        .unwrap();
    // json_encode(['key' => 'Value with quotes \' and ".'])
    let json_value = r#"{"key":"Value with quotes ' and \"."}"#;
    assert_eq!(
        "data-controller=\"my-controller another-controller\" data-my-controller-my-value-value=\"scalar-value\" data-another-controller-another-value-value=\"scalar-value 2\" data-another-controller-json-value-value=\"{&quot;key&quot;:&quot;Value with quotes &#039; and \\&quot;.&quot;}\"",
        string(
            extension
                .append_stimulus_controller(
                    &dto,
                    b"another-controller",
                    &strings(&[
                        ("another-value", "scalar-value 2"),
                        ("jsonValue", json_value)
                    ]),
                    &none(),
                    &none(),
                )
                .unwrap()
        )
    );
}

/// `provideRenderStimulusAction()`.
#[rstest]
#[case::with_default_event(
    "my-controller",
    Some("onClick"),
    None,
    none(),
    "data-action=\"my-controller#onClick\"",
    strings(&[("data-action", "my-controller#onClick")]),
)]
#[case::with_custom_event(
    "my-controller",
    Some("onClick"),
    Some("click"),
    none(),
    "data-action=\"click->my-controller#onClick\"",
    strings(&[("data-action", "click->my-controller#onClick")]),
)]
#[case::with_parameters(
    "my-controller",
    Some("onClick"),
    None,
    array(vec![("bool-param", Value::Bool(true)), ("int-param", Value::Int(4)), ("string-param", Value::from("test"))]),
    "data-action=\"my-controller#onClick\" data-my-controller-bool-param-param=\"true\" data-my-controller-int-param-param=\"4\" data-my-controller-string-param-param=\"test\"",
    strings(&[
        ("data-action", "my-controller#onClick"),
        ("data-my-controller-bool-param-param", "true"),
        ("data-my-controller-int-param-param", "4"),
        ("data-my-controller-string-param-param", "test"),
    ]),
)]
#[case::normalize_name_with_default_event(
    "@symfony/ux-dropzone/dropzone",
    Some("onClick"),
    None,
    none(),
    "data-action=\"symfony--ux-dropzone--dropzone#onClick\"",
    strings(&[("data-action", "symfony--ux-dropzone--dropzone#onClick")]),
)]
#[case::normalize_name_with_custom_event(
    "@symfony/ux-dropzone/dropzone",
    Some("onClick"),
    Some("click"),
    none(),
    "data-action=\"click->symfony--ux-dropzone--dropzone#onClick\"",
    strings(&[("data-action", "click->symfony--ux-dropzone--dropzone#onClick")]),
)]
#[case::normalize_name_with_normalized_parameters_names(
    "my-controller",
    Some("onClick"),
    None,
    array(vec![("boolParam", Value::Bool(true)), ("intParam", Value::Int(4)), ("stringParam", Value::from("test"))]),
    "data-action=\"my-controller#onClick\" data-my-controller-bool-param-param=\"true\" data-my-controller-int-param-param=\"4\" data-my-controller-string-param-param=\"test\"",
    strings(&[
        ("data-action", "my-controller#onClick"),
        ("data-my-controller-bool-param-param", "true"),
        ("data-my-controller-int-param-param", "4"),
        ("data-my-controller-string-param-param", "test"),
    ]),
)]
fn testRenderStimulusAction(
    extension: StimulusTwigExtension,
    #[case] controller_name: &str,
    #[case] action_name: Option<&str>,
    #[case] event_name: Option<&str>,
    #[case] parameters: PhpArray,
    #[case] expected_string: &str,
    #[case] expected_array: PhpArray,
) {
    let dto = extension
        .render_stimulus_action(
            controller_name.as_bytes(),
            action_name.map(str::as_bytes),
            event_name.map(str::as_bytes),
            &parameters,
        )
        .unwrap();
    assert_eq!(expected_string, string(&dto));
    assert_eq!(expected_array, dto.to_array().unwrap());
}

#[rstest]
fn testAppendStimulusAction(extension: StimulusTwigExtension) {
    let dto = extension
        .render_stimulus_action(b"my-controller", Some(b"onClick"), Some(b"click"), &none())
        .unwrap();
    assert_eq!(
        "data-action=\"click->my-controller#onClick change->my-second-controller#onSomethingElse\"",
        string(
            extension
                .append_stimulus_action(
                    &dto,
                    b"my-second-controller",
                    b"onSomethingElse",
                    Some(b"change"),
                    &none(),
                )
                .unwrap()
        )
    );
}

/// `provideRenderStimulusTarget()`.
#[rstest]
#[case::simple(
    "my-controller",
    Some("myTarget"),
    "data-my-controller-target=\"myTarget\"",
    strings(&[("data-my-controller-target", "myTarget")]),
)]
#[case::normalize_name(
    "@symfony/ux-dropzone/dropzone",
    Some("myTarget"),
    "data-symfony--ux-dropzone--dropzone-target=\"myTarget\"",
    strings(&[("data-symfony--ux-dropzone--dropzone-target", "myTarget")]),
)]
fn testRenderStimulusTarget(
    extension: StimulusTwigExtension,
    #[case] controller_name: &str,
    #[case] target_name: Option<&str>,
    #[case] expected_string: &str,
    #[case] expected_array: PhpArray,
) {
    let dto = extension
        .render_stimulus_target(controller_name.as_bytes(), target_name.map(str::as_bytes))
        .unwrap();
    assert_eq!(expected_string, string(&dto));
    assert_eq!(expected_array, dto.to_array().unwrap());
}

#[rstest]
fn testAppendStimulusTarget(extension: StimulusTwigExtension) {
    let dto = extension
        .render_stimulus_target(b"my-controller", Some(b"myTarget"))
        .unwrap();
    assert_eq!(
        "data-my-controller-target=\"myTarget\" data-symfony--ux-dropzone--dropzone-target=\"anotherTarget fooTarget\"",
        string(
            extension
                .append_stimulus_target(
                    &dto,
                    b"@symfony/ux-dropzone/dropzone",
                    Some(b"anotherTarget fooTarget"),
                )
                .unwrap()
        )
    );
}

#[rstest]
fn testAppendDifferentStimulusHelpers(extension: StimulusTwigExtension) {
    let dto = extension
        .render_stimulus_controller(b"first-controller", &none(), &none(), &none())
        .unwrap();
    let dto = extension
        .append_stimulus_target(&dto, b"second-controller", Some(b"anotherTarget"))
        .unwrap();
    let dto = extension
        .append_stimulus_target(dto, b"third-controller", Some(b"foo"))
        .unwrap();
    let dto = extension
        .append_stimulus_action(dto, b"first-controller", b"test", None, &none())
        .unwrap();
    let dto = extension
        .append_stimulus_controller(dto, b"fourth-controller", &none(), &none(), &none())
        .unwrap();
    let dto = extension
        .append_stimulus_action(dto, b"fourth-controller", b"onClick", None, &none())
        .unwrap();

    assert_eq!(
        "data-controller=\"first-controller fourth-controller\" data-action=\"first-controller#test fourth-controller#onClick\" data-second-controller-target=\"anotherTarget\" data-third-controller-target=\"foo\"",
        string(dto)
    );
}
