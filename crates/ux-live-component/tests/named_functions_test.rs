//! Each function of the extension is known by its name, so a template that
//! is read at run time can use it.
//!
//! Upstream: none

use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_ux_live_component::dependency_injection::service_objects::register_classes;
use symfony_ux_live_component::twig::live_component_extension::LiveComponentExtension;
use twig::interpreter::functions::missing;

#[test]
fn each_callable_has_a_function() {
    register_classes(&mut ClassRegistry::new());
    assert_eq!(missing(&LiveComponentExtension), Vec::<String>::new());
}
