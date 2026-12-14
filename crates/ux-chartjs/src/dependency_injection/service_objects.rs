//! The constructors of the bundle's run-time services.
//!
//! A booted container calls them: `chartjs.builder` (a [`ChartBuilder`]
//! object) and `chartjs.twig_extension` (a twig-bridge
//! `ExtensionObject`, so that each thread's environment makes its own
//! extension, with the `stimulus.helper` service).
//!
//! Upstream: none

#![expect(clippy::disallowed_types, reason = "twig shares its extensions (Rc)")]

use std::rc::Rc;

use php_value::value::new_object;
use php_value::{Key, PhpArray, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_stimulus_bundle::dependency_injection::service_objects::{
    STIMULUS_HELPER, StimulusHelperObject,
};
use symfony_twig_bridge::service::ExtensionObject;
use twig::extension::Extension;

use crate::builder::chart_builder::{self, ChartBuilder};
use crate::twig::chart_extension::{self, ChartExtension};

/// `new ChartBuilder()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a class constructor of the container, which can fail"
)]
fn new_chart_builder(_arguments: &PhpArray) -> DiResult<Value> {
    Ok(Value::Object(new_object(ChartBuilder)))
}

/// `new ChartExtension($stimulusHelper)`.
fn new_chart_extension(arguments: &PhpArray) -> DiResult<Value> {
    let value = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
    let is_helper = value
        .as_object()
        .is_some_and(|object| object.downcast_ref::<StimulusHelperObject>().is_some());
    if !is_helper {
        return Err(DiError::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{}::__construct(): Argument #1 ($stimulusHelper) must be of type {STIMULUS_HELPER}, {} given",
                chart_extension::CLASS,
                value.debug_type()
            ),
        ));
    }
    Ok(ExtensionObject::value(chart_extension::CLASS, move || {
        let extension: Rc<dyn Extension> = Rc::new(ChartExtension::new(value.clone()));
        Ok(extension)
    }))
}

/// A class constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Declares to `registry` the constructors of the bundle's run-time
/// services.
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 2] = [
        (chart_builder::CLASS, new_chart_builder),
        (chart_extension::CLASS, new_chart_extension),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
