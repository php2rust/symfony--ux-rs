//! The constructors of the bundle's run-time services.
//!
//! A booted container calls them: `twig.extension.react` (a twig-bridge
//! `ExtensionObject`, so that each thread's environment makes its own
//! extension, with the `stimulus.helper` service). The `AssetMapper`
//! compilers have none: the asset-mapper port makes no compiler service
//! at run time.
//!
//! Upstream: none

#![expect(clippy::disallowed_types, reason = "twig shares its extensions (Rc)")]

use std::rc::Rc;

use php_value::{Key, PhpArray, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_stimulus_bundle::dependency_injection::service_objects::{
    STIMULUS_HELPER, StimulusHelperObject,
};
use symfony_twig_bridge::service::ExtensionObject;
use twig::extension::Extension;

use crate::twig::react_component_extension::{self, ReactComponentExtension};

/// `new ReactComponentExtension($stimulusHelper)`.
fn new_react_component_extension(arguments: &PhpArray) -> DiResult<Value> {
    let value = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
    let is_helper = value
        .as_object()
        .is_some_and(|object| object.downcast_ref::<StimulusHelperObject>().is_some());
    if !is_helper {
        return Err(DiError::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{}::__construct(): Argument #1 ($stimulusHelper) must be of type {STIMULUS_HELPER}, {} given",
                react_component_extension::CLASS,
                value.debug_type()
            ),
        ));
    }
    Ok(ExtensionObject::value(
        react_component_extension::CLASS,
        move || {
            let extension: Rc<dyn Extension> = Rc::new(ReactComponentExtension::new(value.clone()));
            Ok(extension)
        },
    ))
}

/// Declares to `registry` the constructors of the bundle's run-time
/// services.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = react_component_extension::CLASS;
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(new_react_component_extension);
    registry.add_class(metadata);
}
