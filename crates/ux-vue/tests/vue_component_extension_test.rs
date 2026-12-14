//! Port of tests/Twig/VueComponentExtensionTest.php: the extension is the
//! booted kernel's `twig.extension.vue` service (a public alias); the
//! test renders through the extension the service makes.
//!
//! Upstream: symfony/ux-vue tests/Twig/VueComponentExtensionTest.php

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_dependency_injection::InvalidBehavior;
use symfony_twig_bridge::service::ExtensionObject;
use symfony_ux_vue::twig::vue_component_extension::VueComponentExtension;

use crate::test_kernel::{booted_kernel, one_at_a_time};

/// `$extension->renderVueComponent($componentName, $props)`, where
/// `$extension` is `$kernel->getContainer()->get('test.twig.extension.vue')`
/// of a booted kernel.
fn render(component_name: &str, props: &PhpArray) -> String {
    let _one = one_at_a_time();
    let kernel = booted_kernel("test", true).unwrap();
    kernel.boot().unwrap();
    let service = kernel
        .get_container()
        .unwrap()
        .get("test.twig.extension.vue", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let extension = ExtensionObject::of(&service).unwrap().extension().unwrap();
    let extension = extension
        .as_any()
        .unwrap()
        .downcast_ref::<VueComponentExtension>()
        .unwrap();
    extension
        .render_vue_component(component_name.as_bytes(), props)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[rstest]
fn testRenderComponent() {
    let rendered = render(
        "SubDir/MyComponent",
        &php_array!["fullName" => "Titouan Galopin"],
    );

    assert_eq!(
        "data-controller=\"symfony--ux-vue--vue\" data-symfony--ux-vue--vue-component-value=\"SubDir/MyComponent\" data-symfony--ux-vue--vue-props-value=\"{&quot;fullName&quot;:&quot;Titouan Galopin&quot;}\"",
        rendered
    );
}

#[rstest]
fn testRenderComponentWithoutProps() {
    let rendered = render("SubDir/MyComponent", &PhpArray::new());

    assert_eq!(
        "data-controller=\"symfony--ux-vue--vue\" data-symfony--ux-vue--vue-component-value=\"SubDir/MyComponent\"",
        rendered
    );
}
