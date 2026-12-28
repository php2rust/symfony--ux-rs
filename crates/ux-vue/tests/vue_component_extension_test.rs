//! Port of tests/Twig/VueComponentExtensionTest.php.
//!
//! Upstream: symfony/ux-vue tests/Twig/VueComponentExtensionTest.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_framework_bundle::test::TestContainer;
use symfony_twig_bridge::service::ExtensionObject;
use symfony_ux_vue::twig::vue_component_extension::VueComponentExtension;

use crate::test_kernel::{Use, kernel};

/// `$kernel->boot()`, then `$extension->renderVueComponent(...)` on
/// `test.twig.extension.vue`.
fn render(props: &PhpArray) -> String {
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
        .get("test.twig.extension.vue", InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default();
    let extension = ExtensionObject::of(&initialize_lazy_object(&extension).unwrap())
        .unwrap()
        .extension()
        .unwrap();
    let extension = extension
        .as_any()
        .unwrap()
        .downcast_ref::<VueComponentExtension>()
        .unwrap();
    extension
        .render_vue_component(b"SubDir/MyComponent", props)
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
    let rendered = render(&full_name());

    assert_eq!(
        "data-controller=\"symfony--ux-vue--vue\" data-symfony--ux-vue--vue-component-value=\"SubDir/MyComponent\" data-symfony--ux-vue--vue-props-value=\"{&quot;fullName&quot;:&quot;Titouan Galopin&quot;}\"",
        rendered
    );
}

#[test]
fn testRenderComponentWithoutProps() {
    let rendered = render(&PhpArray::new());

    assert_eq!(
        "data-controller=\"symfony--ux-vue--vue\" data-symfony--ux-vue--vue-component-value=\"SubDir/MyComponent\"",
        rendered
    );
}
