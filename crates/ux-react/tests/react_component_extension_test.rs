//! Port of tests/Twig/ReactComponentExtensionTest.php: the extension is the
//! booted kernel's `twig.extension.react` service (a public alias); the
//! test renders through the extension the service makes.
//!
//! Upstream: symfony/ux-react tests/Twig/ReactComponentExtensionTest.php

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_dependency_injection::InvalidBehavior;
use symfony_twig_bridge::service::ExtensionObject;
use symfony_ux_react::twig::react_component_extension::ReactComponentExtension;

use crate::test_kernel::{booted_kernel, one_at_a_time};

/// `$extension->renderReactComponent($componentName, $props, $options)`, where
/// `$extension` is `$kernel->getContainer()->get('test.twig.extension.react')`
/// of a booted kernel.
fn render(component_name: &str, props: &PhpArray, options: &PhpArray) -> String {
    let _one = one_at_a_time();
    let kernel = booted_kernel("test", true).unwrap();
    kernel.boot().unwrap();
    let service = kernel
        .get_container()
        .unwrap()
        .get("test.twig.extension.react", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let extension = ExtensionObject::of(&service).unwrap().extension().unwrap();
    let extension = extension
        .as_any()
        .unwrap()
        .downcast_ref::<ReactComponentExtension>()
        .unwrap();
    extension
        .render_react_component(component_name.as_bytes(), props, options)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[rstest]
fn testRenderComponent() {
    let rendered = render(
        "SubDir/MyComponent",
        &php_array!["fullName" => "Titouan Galopin"],
        &PhpArray::new(),
    );

    assert_eq!(
        "data-controller=\"symfony--ux-react--react\" data-symfony--ux-react--react-component-value=\"SubDir/MyComponent\" data-symfony--ux-react--react-props-value=\"{&quot;fullName&quot;:&quot;Titouan Galopin&quot;}\"",
        rendered
    );
}

/// `provideOptions()`.
#[rstest]
#[case::permanent(
    php_array!["permanent" => true],
    Some("data-symfony--ux-react--react-permanent-value=\"true\""),
)]
#[case::not_permanent(
    php_array!["permanent" => false],
    Some("data-symfony--ux-react--react-permanent-value=\"false\""),
)]
#[case::permanent_not_bool(php_array!["permanent" => 12345], None)]
#[case::no_permanent(PhpArray::new(), None)]
fn testRenderComponentWithOptions(#[case] options: PhpArray, #[case] expected: Option<&str>) {
    let rendered = render(
        "SubDir/MyComponent",
        &php_array!["fullName" => "Titouan Galopin"],
        &options,
    );

    assert!(rendered.contains("data-controller=\"symfony--ux-react--react\" data-symfony--ux-react--react-component-value=\"SubDir/MyComponent\" data-symfony--ux-react--react-props-value=\"{&quot;fullName&quot;:&quot;Titouan Galopin&quot;}\""));
    match expected {
        None => assert!(!rendered.contains("data-symfony--ux-react--react-permanent-value")),
        Some(expected) => assert!(rendered.contains(expected)),
    }
}

#[rstest]
fn testRenderComponentWithoutProps() {
    let rendered = render("SubDir/MyComponent", &PhpArray::new(), &PhpArray::new());

    assert_eq!(
        "data-controller=\"symfony--ux-react--react\" data-symfony--ux-react--react-component-value=\"SubDir/MyComponent\"",
        rendered
    );
}
