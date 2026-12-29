//! `UXCssBundle` against what PHP recorded in `data/kernel.json`
//! (`scripts/record.sh css-kernel`): the reference of its configuration,
//! the services that it loads, and the template iterator of the compiled
//! container.
//!
//! Upstream: none

use php_value::json::{decode_assoc, encode};
use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_config::definition::dumper::YamlReferenceDumper;
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::{ContainerBuilder, Reference};
use symfony_ux_css::ux_css_bundle::UxCssBundle;

use super::test_kernel::recorded;
use crate::json;

/// The recorded value at `key`, as a PHP value.
fn recorded_value(key: &str) -> Value {
    decode_assoc(recorded(key).to_string().as_bytes(), 512, false).unwrap()
}

/// An argument as the recorder describes it.
fn describe(value: &Value) -> Value {
    if let Some(closure) = ServiceClosureArgument::from_value(value) {
        let inner = closure.values().values().next().map(describe);
        return php_array!["closure" => inner.unwrap_or_default()].into();
    }
    if let Some(reference) = Reference::from_value(value) {
        return php_array![
            "service" => reference.id(),
            "invalid" => reference.invalid_behavior() as i64,
        ]
        .into();
    }
    match value {
        Value::Array(array) => Value::Array(
            array
                .iter()
                .map(|(key, value)| (key.clone(), describe(value)))
                .collect::<PhpArray>(),
        ),
        value => value.clone(),
    }
}

fn text(value: &Value) -> String {
    encode(value, 0, 512).unwrap().json.unwrap()
}

fn container(debug: bool) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    let bundles = php_array!["TwigBundle" => "Symfony\\Bundle\\TwigBundle\\TwigBundle"];
    for (name, value) in [
        ("kernel.debug", Value::from(debug)),
        ("kernel.bundles", Value::from(bundles)),
        ("kernel.build_dir", Value::from("/tmp")),
        ("kernel.environment", Value::from("test")),
    ] {
        container.set_parameter(name, value).unwrap();
    }
    container
}

#[test]
fn the_configuration_has_the_recorded_reference() {
    let extension = UxCssBundle::bundle()
        .get_container_extension()
        .unwrap()
        .unwrap();
    let configuration = extension.get_configuration(&[], &container(true)).unwrap();
    let reference = YamlReferenceDumper::new().dump(&*configuration).unwrap();
    assert_eq!(
        recorded("tree").as_str().unwrap(),
        String::from_utf8(reference).unwrap()
    );
}

#[rstest]
#[case::debug("debug", true, "{}")]
#[case::prod("prod", false, r#"{"strict_tokens": false}"#)]
#[case::static_css(
    "static",
    false,
    r#"{"static_css": {"css": [{"properties": {"p": ["*"]}, "conditions": ["hover"]}]}}"#
)]
fn the_bundle_loads_the_recorded_services(
    #[case] name: &str,
    #[case] debug: bool,
    #[case] more: &str,
) {
    let mut config = json(r#"{"tokens": {"spacing": {"md": "1rem"}}}"#);
    for (key, value) in &json(more) {
        config.insert(key.clone(), value.clone());
    }
    let mut container = container(debug);
    UxCssBundle::bundle()
        .get_container_extension()
        .unwrap()
        .unwrap()
        .load(&[config.into()], &mut container)
        .unwrap();

    let expected = recorded_value("definitions");
    let expected = expected.as_array().unwrap();
    let expected = expected.get(&name.into()).unwrap().as_array().unwrap();
    let definitions = container.get_definitions();
    let ids: Vec<String> = definitions
        .iter()
        .map(|(id, _)| id.to_owned())
        .filter(|id| id != "service_container")
        .collect();
    let expected_ids: Vec<String> = expected.iter().map(|(id, _)| crate::key(id)).collect();
    assert_eq!(expected_ids, ids);
    for (id, expected) in expected {
        let definition = container.get_definition(&crate::key(id)).unwrap();
        let actual = php_array![
            "class" => definition.class().map_or(Value::Null, Value::from),
            "factory" => definition.factory(),
            "arguments" => describe(&Value::Array(definition.arguments())),
            "tags" => definition.tags(),
        ];
        assert_eq!(text(expected), text(&Value::Array(actual)), "{id:?}");
    }
}

#[test]
fn the_recorded_template_iterator_is_the_one_of_the_compiler_pass() {
    use symfony_dependency_injection::compiler::CompilerPassInterface as _;
    use symfony_ux_css::dependency_injection::compiler::template_iterator_pass::TemplateIteratorPass;

    let mut container = container(false);
    UxCssBundle::bundle()
        .get_container_extension()
        .unwrap()
        .unwrap()
        .load(&[PhpArray::new().into()], &mut container)
        .unwrap();
    container
        .register("twig.template_iterator", Some("TemplateIterator"))
        .unwrap();
    TemplateIteratorPass.process(&mut container).unwrap();
    let dumper = container
        .get_definition("ux_css.stylesheet_dumper")
        .unwrap();
    let arguments = dumper.arguments();
    let iterator = arguments.get(&Key::Int(3)).unwrap();
    assert_eq!(
        text(&recorded_value("template_iterator")),
        text(&describe(iterator))
    );
    let iterator = container
        .get_definition(".ux_css.template_iterator")
        .unwrap();
    assert!(!iterator.is_shared());
}
