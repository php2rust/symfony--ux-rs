//! The constructors of the bundle's run-time services.
//!
//! A booted container calls them: `twig.extension.react` (a twig-bridge
//! `ExtensionObject`, so that each thread's environment makes its own
//! extension). The extension renders with a helper of the environment
//! that renders the template.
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

use crate::twig::react_component_extension::{EXTENSION, ReactComponentExtension};

/// `new ReactComponentExtension($stimulusHelper)`.
fn new_react_component_extension(arguments: &PhpArray) -> DiResult<Value> {
    let helper = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
    let is_helper = helper
        .as_object()
        .is_some_and(|object| object.downcast_ref::<StimulusHelperObject>().is_some());
    if !is_helper {
        return Err(DiError::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{EXTENSION}::__construct(): Argument #1 ($stimulusHelper) must be of type {STIMULUS_HELPER}, {} given",
                helper.debug_type()
            ),
        ));
    }
    // The helper's environment is the `twig` service that adds the
    // extension, which must not be asked for its charset while it adds
    // its extensions: the extension without a helper uses a helper of the
    // environment that renders (`render_react_component_function()`).
    Ok(ExtensionObject::value(EXTENSION, || {
        let extension: Rc<dyn Extension> = Rc::new(ReactComponentExtension::default());
        Ok(extension)
    }))
}

/// A class constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Declares to `registry` the constructors of the bundle's run-time
/// services.
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 1] = [(EXTENSION, new_react_component_extension)];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
