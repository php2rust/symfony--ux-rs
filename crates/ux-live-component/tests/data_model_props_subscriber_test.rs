//! tests/Integration/EventListener/DataModelPropsSubscriberTest.php: the
//! `ux.twig_component.component_renderer` service of a booted test
//! kernel gives a `data-model` prop of a parent live component to its
//! child components.
//!
//! Upstream: symfony/ux-live-component tests/Integration/EventListener/DataModelPropsSubscriberTest.php

use php_value::{PhpArray, Value};
use symfony_cache::{NullAdapter, PhpArrayAdapter};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_ux_live_component::dependency_injection::live_component_extension::TEMPLATES_MAP_FILENAME;
use symfony_ux_twig_component::component_renderer_interface::ComponentRendererInterface;
use symfony_ux_twig_component::dependency_injection::service_objects::component_renderer_of;

use crate::test_kernel::{kernel_test_case, one_at_a_time};

const CLASS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Integration\\EventListener\\DataModelPropsSubscriberTest";

/// `['id' => 'dummy-live-id']`: the `attributes` prop that keeps the
/// `DeterministicTwigIdCalculator` from asking for a template.
fn dummy_live_id() -> Value {
    let mut attributes = PhpArray::new();
    attributes.insert("id", Value::from("dummy-live-id"));
    Value::Array(attributes)
}

/// `$renderer->createAndRender($name, $props)` in a booted kernel, after
/// `addTemplateMap()` of `template_map` (obscured name, template name).
fn create_and_render(name: &str, props: PhpArray, template_map: Option<(&str, &str)>) -> String {
    let _one = one_at_a_time();
    let test = kernel_test_case(CLASS);
    let html = test
        .with_test_container(|container| {
            if let Some((obscured_name, template_name)) = template_map {
                let cache_dir = container.get_parameter("kernel.cache_dir")?;
                let file = format!("{}/{TEMPLATES_MAP_FILENAME}", text(&cache_dir));
                let mut map = PhpArray::new();
                map.insert(obscured_name, Value::from(template_name));
                let mut values = PhpArray::new();
                values.insert("map", Value::Array(map));
                PhpArrayAdapter::create(file.as_str(), NullAdapter::new())
                    .warm_up(&values)
                    .expect("template map");
            }
            let renderer = container
                .get(
                    "ux.twig_component.component_renderer",
                    InvalidBehavior::Exception,
                )?
                .expect("renderer");
            let twig = container
                .get("twig", InvalidBehavior::Exception)?
                .expect("twig");
            let renderer = component_renderer_of(&renderer).expect("component renderer");
            let html = EnvironmentObject::of(&twig)
                .expect("twig environment")
                .with_environment(|env| renderer.create_and_render(env, name.as_bytes(), props))
                .expect("rendered");
            Ok(String::from_utf8_lossy(&html).into_owned())
        })
        .unwrap();
    test.tear_down().unwrap();
    html
}

#[test]
fn testDataModelPropsAreSharedToChild() {
    let mut props = PhpArray::new();
    // content is mapped down to "value" in a child component
    props.insert("content", Value::from("Hello data-model!"));
    props.insert("content2", Value::from("Value for second child"));
    props.insert("attributes", dummy_live_id());

    let html = create_and_render("parent_form_component", props, None);

    assert!(
        html.contains("<textarea data-model=\"content:value\">Hello data-model!</textarea>"),
        "{html}"
    );
    assert!(
        html.contains("<textarea data-model=\"content2:value\">Value for second child</textarea>"),
        "{html}"
    );
}

#[test]
fn testDataModelPropsAreAvailableInEmbeddedComponents() {
    let mut props = PhpArray::new();
    props.insert("attributes", dummy_live_id());

    let html = create_and_render(
        "parent_component_data_model",
        props,
        Some((
            "684c45bf85d3461dbe587407892e59d8",
            "components/parent_component_data_model.html.twig",
        )),
    );

    assert!(
        html.contains("<textarea data-model=\"content\">default content on mount</textarea>"),
        "{html}"
    );
    assert!(
        html.contains("<input data-model=\"content\" value=\"default content on mount\" />"),
        "{html}"
    );
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}
