//! Port of tests/Twig/ReactComponentExtensionTest.php.
//!
//! Upstream: symfony/ux-react tests/Twig/ReactComponentExtensionTest.php

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_framework_bundle::test::TestContainer;
use symfony_twig_bridge::service::ExtensionObject;
use symfony_ux_react::twig::react_component_extension::ReactComponentExtension;

use crate::test_kernel::{Use, kernel};

/// `$kernel->boot()`, then `$extension->renderReactComponent(...)` on
/// `test.twig.extension.react`.
fn render(props: &PhpArray, options: &PhpArray) -> String {
    let kernel = kernel(Use::Boot);
    kernel.boot().unwrap();
    let service_container = kernel
        .get_container()
        .unwrap()
        .get("test.service_container", InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default();
    let container = TestContainer::from_value(&service_container).expect("test container");

    // Twig's lazy extensions: the container gives the lazy object.
    let extension = container
        .get("test.twig.extension.react", InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default();
    let extension = ExtensionObject::of(&initialize_lazy_object(&extension).unwrap())
        .unwrap()
        .extension()
        .unwrap();
    let extension = extension
        .as_any()
        .unwrap()
        .downcast_ref::<ReactComponentExtension>()
        .unwrap();
    extension
        .render_react_component(b"SubDir/MyComponent", props, options)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// `['fullName' => 'Titouan Galopin']`.
fn full_name() -> PhpArray {
    php_array!["fullName" => "Titouan Galopin"]
}

#[test]
fn testRenderComponent() {
    let rendered = render(&full_name(), &PhpArray::new());

    assert_eq!(
        "data-controller=\"symfony--ux-react--react\" data-symfony--ux-react--react-component-value=\"SubDir/MyComponent\" data-symfony--ux-react--react-props-value=\"{&quot;fullName&quot;:&quot;Titouan Galopin&quot;}\"",
        rendered
    );
}

#[rstest]
#[case::permanent(php_array!["permanent" => true], Some("data-symfony--ux-react--react-permanent-value=\"true\""))]
#[case::not_permanent(php_array!["permanent" => false], Some("data-symfony--ux-react--react-permanent-value=\"false\""))]
#[case::permanent_not_bool(php_array!["permanent" => 12345], None)]
#[case::no_permanent(PhpArray::new(), None)]
fn testRenderComponentWithOptions(#[case] options: PhpArray, #[case] expected: Option<&str>) {
    let rendered = render(&full_name(), &options);

    assert!(rendered.contains("data-controller=\"symfony--ux-react--react\" data-symfony--ux-react--react-component-value=\"SubDir/MyComponent\" data-symfony--ux-react--react-props-value=\"{&quot;fullName&quot;:&quot;Titouan Galopin&quot;}\""));
    match expected {
        None => assert!(!rendered.contains("data-symfony--ux-react--react-permanent-value")),
        Some(expected) => assert!(rendered.contains(expected)),
    }
}

#[test]
fn testRenderComponentWithoutProps() {
    let rendered = render(&PhpArray::new(), &PhpArray::new());

    assert_eq!(
        "data-controller=\"symfony--ux-react--react\" data-symfony--ux-react--react-component-value=\"SubDir/MyComponent\"",
        rendered
    );
}
