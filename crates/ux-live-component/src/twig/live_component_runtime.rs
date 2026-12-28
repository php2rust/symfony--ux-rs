//! Port of `Symfony\UX\LiveComponent\Twig\LiveComponentRuntime`
//! (internal): the runtime of the `component_url` and `live_action`
//! functions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Twig/LiveComponentRuntime.php
#![expect(
    clippy::disallowed_types,
    reason = "the hydrator and the metadata factory are shared with the services of their thread (Rc), as PHP shares objects"
)]

use std::fmt;
use std::rc::Rc;

use php_value::json::encode;
use php_value::ops::to_string;
use php_value::value::new_object;
use php_value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};
use symfony_stimulus_bundle::dto::stimulus_attributes::StimulusAttributes;
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use symfony_ux_twig_component::component_factory::ComponentFactory;
use twig::Error;
use twig::runtime::{Call, R, to_php_string};

use crate::live_component_hydrator::LiveComponentHydrator;
use crate::metadata::live_component_metadata_factory::{
    Error as MetadataError, LiveComponentMetadataFactory,
};

/// The runtime's class.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\Twig\\LiveComponentRuntime";

/// `final class LiveComponentRuntime`.
pub struct LiveComponentRuntime {
    hydrator: Rc<LiveComponentHydrator>,
    factory: ComponentFactory,
    url_generator: Box<dyn UrlGeneratorInterface>,
    metadata_factory: Rc<LiveComponentMetadataFactory>,
    stimulus_helper: StimulusHelper,
}

impl fmt::Debug for LiveComponentRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveComponentRuntime")
            .finish_non_exhaustive()
    }
}

/// A PHP exception as a Twig error.
fn thrown(error: Thrown) -> Error {
    error.into()
}

/// The metadata factory's error as a Twig error.
fn metadata_error(error: MetadataError) -> Error {
    match error {
        MetadataError::Twig(error) => error,
        MetadataError::Thrown(error) => thrown(error),
    }
}

/// `UrlGeneratorInterface::*` from the component's `url_reference_type`.
const fn reference_type(value: &Value) -> ReferenceType {
    match value {
        Value::Int(0) => ReferenceType::AbsoluteUrl,
        Value::Int(2) => ReferenceType::RelativePath,
        Value::Int(3) => ReferenceType::NetworkPath,
        _ => ReferenceType::AbsolutePath,
    }
}

impl LiveComponentRuntime {
    /// `new LiveComponentRuntime($hydrator, $factory, $urlGenerator,
    /// $metadataFactory, $stimulusHelper)`.
    #[must_use]
    pub fn new(
        hydrator: Rc<LiveComponentHydrator>,
        factory: ComponentFactory,
        url_generator: Box<dyn UrlGeneratorInterface>,
        metadata_factory: Rc<LiveComponentMetadataFactory>,
        stimulus_helper: StimulusHelper,
    ) -> Self {
        Self {
            hydrator,
            factory,
            url_generator,
            metadata_factory,
            stimulus_helper,
        }
    }

    /// `getComponentUrl($name, $props)`: the URL of the component's route
    /// with its dehydrated props.
    ///
    /// # Errors
    ///
    /// What mounting, dehydrating or generating the URL throws.
    pub fn get_component_url(&self, name: &[u8], props: PhpArray) -> Result<PhpString, Error> {
        let mounted = self.factory.create(name, props)?;
        let metadata = self
            .metadata_factory
            .get_metadata(mounted.name())
            .map_err(metadata_error)?;
        let props = self
            .hydrator
            .dehydrate(mounted.component(), mounted.attributes(), &metadata)
            .map_err(thrown)?;
        let json = encode(&Value::Array(props.get_props().clone()), 0, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .map_or(Value::Bool(false), Value::from);
        let mut params = PhpArray::new();
        params.insert(
            Key::from("_live_component"),
            Value::String(PhpString::from(mounted.name())),
        );
        params.insert(Key::from("props"), json);

        let metadata = self.factory.metadata_for(mounted.name())?;
        let route = to_string(&metadata.get("route", Value::Null)).map_err(thrown)?;

        self.url_generator
            .generate(
                route.as_bytes(),
                params,
                reference_type(&metadata.get("url_reference_type", Value::Null)),
            )
            .map_err(|e| Error::exception(e.class().name(), e.message().as_bytes().to_vec()))
    }

    /// `liveAction($actionName, $parameters, $modifiers, $event)`.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for a modifier value with `)`
    /// or `,`, and PHP's error for one that is not a string.
    pub fn live_action(
        &self,
        action_name: &str,
        mut parameters: PhpArray,
        modifiers: &PhpArray,
        event: Option<&[u8]>,
    ) -> Result<StimulusAttributes, Error> {
        let attributes = self.stimulus_helper.create_stimulus_attributes();

        let mut modifier_parts = Vec::new();
        for (key, value) in modifiers.iter() {
            let key = to_string(&key.to_value())
                .map_err(thrown)?
                .to_string_lossy()
                .into_owned();
            modifier_parts.push(if value.is_truthy() {
                let value = to_string(value).map_err(thrown)?;
                // the action parameter has no escaping: these characters would end
                // the value of the modifier
                if value.as_bytes().iter().any(|byte| b"),".contains(byte)) {
                    return Err(Error::exception(
                        "InvalidArgumentException",
                        format!(
                            "The value of the \"{key}\" modifier cannot contain \")\" or \",\"."
                        ),
                    ));
                }
                format!("{key}({})", value.to_string_lossy())
            } else {
                key
            });
        }

        let mut parts: Vec<&str> = action_name.split(':').collect();
        let first = parts.remove(0);

        let action = if modifier_parts.is_empty() {
            first.to_owned()
        } else {
            format!("{}|{first}", modifier_parts.join("|"))
        };
        parameters.insert(Key::from("action"), Value::from(action.as_str()));

        let mut name = "action".to_owned();

        if !parts.is_empty() {
            name.push(':');
            name.push_str(&parts.join(":"));
        }

        attributes.add_action(b"live", name.as_bytes(), event, &parameters)?;

        Ok(attributes)
    }
}

/// PHP's `TypeError` for an argument of a runtime method.
fn type_error(
    method: &str,
    position: usize,
    parameter: &str,
    expected: &str,
    given: &Value,
) -> Error {
    Error::exception(
        "TypeError",
        format!(
            "{CLASS}::{method}(): Argument #{position} (${parameter}) must be of type {expected}, {} given",
            given.debug_type()
        ),
    )
}

/// A `string` argument (scalars and stringable objects are converted, as
/// PHP does without strict types).
fn string_arg(method: &str, position: usize, parameter: &str, value: &Value) -> R<PhpString> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => to_php_string(value),
        Value::Object(o) if o.is_stringable() => to_php_string(value),
        other => Err(type_error(method, position, parameter, "string", other)),
    }
}

/// An `array` argument; `[]` when not given.
fn array_arg(method: &str, position: usize, parameter: &str, value: Option<Value>) -> R<PhpArray> {
    match value {
        None => Ok(PhpArray::new()),
        Some(Value::Array(array)) => Ok(array),
        Some(other) => Err(type_error(method, position, parameter, "array", &other)),
    }
}

/// The `component_url` function: `getRuntime(LiveComponentRuntime::class)->getComponentUrl()`.
pub fn component_url_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let mut arguments = arguments.into_iter();
    let name = string_arg(
        "getComponentUrl",
        1,
        "name",
        &arguments.next().unwrap_or_default(),
    )?;
    let props = array_arg("getComponentUrl", 2, "props", arguments.next())?;
    let runtime = call.env.runtime_of::<LiveComponentRuntime>(CLASS)?;
    Ok(Value::String(
        runtime.get_component_url(name.as_bytes(), props)?,
    ))
}

/// The `live_action` function: `getRuntime(LiveComponentRuntime::class)->liveAction()`.
pub fn live_action_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let mut arguments = arguments.into_iter();
    let action_name = string_arg(
        "liveAction",
        1,
        "actionName",
        &arguments.next().unwrap_or_default(),
    )?;
    let parameters = array_arg("liveAction", 2, "parameters", arguments.next())?;
    let modifiers = array_arg("liveAction", 3, "modifiers", arguments.next())?;
    let event = match arguments.next() {
        None | Some(Value::Null) => None,
        Some(value) => Some(string_arg("liveAction", 4, "event", &value)?),
    };
    let runtime = call.env.runtime_of::<LiveComponentRuntime>(CLASS)?;
    let attributes = runtime.live_action(
        &action_name.to_string_lossy(),
        parameters,
        &modifiers,
        event.as_ref().map(PhpString::as_bytes),
    )?;
    Ok(Value::Object(new_object(attributes)))
}
