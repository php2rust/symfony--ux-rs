//! The fixture components of the test kernel (`tests/Fixtures/Component`)
//! that the kernel tests render: their classes, as reflection reads them,
//! and the constructors of their services.
//!
//! Upstream: none

use php_value::Value;
use php_value::reflection::ClassInfo;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_ux_twig_component::attribute::ComponentClass;
use symfony_ux_twig_component::dependency_injection::service_objects::register_component_class;

use crate::live_fixtures::FixtureClass;

/// The fixture components' namespace.
const NAMESPACE: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\";

/// `#[AsTwigComponent('input_component')] final class InputComponent {}`.
fn input_component() -> ClassInfo {
    ClassInfo::new(&format!("{NAMESPACE}InputComponent"))
}

/// Declares a component class that is not live, and the constructor of
/// its service (`new $class()`).
fn twig_component(registry: &mut ClassRegistry, info: ClassInfo) {
    register_component_class(ComponentClass::new(info.clone()));
    let class = info.name.clone();
    let fixture = FixtureClass::plain(info);
    let metadata = registry
        .class(&class)
        .map_or_else(|| ClassMetadata::class(&class), |c| (*c).clone())
        .with_constructor(move |_| Ok(Value::Object(fixture.create())));
    registry.add_class(metadata);
}

/// Declares the fixture components to `registry`.
pub fn register(registry: &mut ClassRegistry) {
    twig_component(registry, input_component());
}
