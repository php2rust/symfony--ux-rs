//! The bundle's services as PHP objects, and their constructors.
//!
//! A container made by symfony-rs's `ContainerBuilder` holds PHP values.
//! [`register_classes`] declares the Twig extension and runtime classes
//! the bundle's definitions name, with their constructors.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig shares its extensions and runtimes (Rc)"
)]

use std::rc::Rc;

use mercure_bundle::service_objects::hub_of;
use php_value::{PhpArray, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_stimulus_bundle::dependency_injection::service_objects::stimulus_helper_of;
use symfony_twig_bridge::service::{ExtensionObject, RuntimeObject};
use twig::extension::Extension;
use twig::runtime_loader::Runtime;

use crate::twig::notify_extension::{CLASS as TWIG_EXTENSION, NotifyExtension};
use crate::twig::notify_runtime::{CLASS as NOTIFY_RUNTIME, NotifyRuntime};

/// `HubInterface::class`.
const HUB_INTERFACE: &str = "Symfony\\Component\\Mercure\\HubInterface";
/// `StimulusHelper::class`.
const STIMULUS_HELPER: &str = "Symfony\\UX\\StimulusBundle\\Helper\\StimulusHelper";

/// The `TypeError` of argument `position` (1-based) of `class`'s
/// constructor.
fn type_error(class: &str, position: usize, name: &str, types: &str, value: &Value) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{position} (${name}) must be of type {types}, {} given",
            value.debug_type()
        ),
    )
}

/// Argument `index` (0-based); `null` when it was not passed.
fn argument(arguments: &PhpArray, index: usize) -> Value {
    arguments.values().nth(index).cloned().unwrap_or_default()
}

/// `new NotifyRuntime($hub, $stimulusHelper)`.
fn new_notify_runtime(arguments: &PhpArray) -> DiResult<Value> {
    let hub = argument(arguments, 0);
    let hub =
        hub_of(&hub).ok_or_else(|| type_error(NOTIFY_RUNTIME, 1, "hub", HUB_INTERFACE, &hub))?;
    let helper = argument(arguments, 1);
    let stimulus_helper = stimulus_helper_of(&helper).ok_or_else(|| {
        type_error(
            NOTIFY_RUNTIME,
            2,
            "stimulusHelper",
            STIMULUS_HELPER,
            &helper,
        )
    })?;
    Ok(RuntimeObject::value(NOTIFY_RUNTIME, move || {
        let runtime: Runtime = Rc::new(NotifyRuntime::new(hub.clone(), stimulus_helper.clone()));
        Ok(runtime)
    }))
}

/// `new NotifyExtension()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a class constructor"
)]
fn new_twig_extension(_arguments: &PhpArray) -> DiResult<Value> {
    Ok(ExtensionObject::value(TWIG_EXTENSION, || {
        let extension: Rc<dyn Extension> = Rc::new(NotifyExtension);
        Ok(extension)
    }))
}

/// A class constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Declares to `registry` the classes of the bundle's services, with
/// their constructors.
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 2] = [
        (TWIG_EXTENSION, new_twig_extension),
        (NOTIFY_RUNTIME, new_notify_runtime),
    ];
    for (class, constructor) in constructors {
        registry.add_class(ClassMetadata::class(class).with_constructor(constructor));
    }
}
