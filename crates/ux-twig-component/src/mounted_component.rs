//! Port of `Symfony\UX\TwigComponent\MountedComponent`: a component
//! object with its name, its attributes, its input props, its extra
//! metadata and the context it provides to its children.
//!
//! The object is a PHP object handle ([`MountedComponentHandle`]): the
//! `ComponentStack`, the renderer and the templates share one instance,
//! so `addExtraMetadata()` and `provide()` change state behind a
//! [`Mutex`].
//!
//! Upstream: symfony/ux-twig-component src/MountedComponent.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use php_value::{Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_stimulus_bundle::dto::stimulus_attributes::string_argument;
use twig::Error;

use crate::component_attributes::ComponentAttributes;

/// The PHP class name.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\MountedComponent";

/// A `MountedComponent` object: a PHP object is a handle, and every copy
/// of it refers to the same instance (PHP's `===` is
/// [`Arc::ptr_eq`]). It is a [`php_value::Object`] too.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP object is a handle: the component stack, the renderer and the templates share one instance"
)]
pub type MountedComponentHandle = Arc<MountedComponent>;

/// The `ComponentAttributes` object of a component, shared as in PHP.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP object is a handle: getAttributes() gives the same instance each time"
)]
pub type ComponentAttributesHandle = Arc<ComponentAttributes>;

/// The arrays that `addExtraMetadata()` and `provide()` change.
#[derive(Debug, Default)]
struct State {
    extra_metadata: PhpArray,
    provided_context: PhpArray,
}

/// `MountedComponent`.
pub struct MountedComponent {
    name: Vec<u8>,
    component: Object,
    attributes: ComponentAttributesHandle,
    /// `null` when the component was not created from input props (it
    /// was hydrated from a request).
    input_props: Option<PhpArray>,
    state: Mutex<State>,
}

impl fmt::Debug for MountedComponent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MountedComponent")
            .field("name", &String::from_utf8_lossy(&self.name))
            .finish_non_exhaustive()
    }
}

/// The error for a lock that a panic left poisoned.
fn poisoned() -> Error {
    Error::exception("Error", "The MountedComponent state is not available")
}

impl MountedComponent {
    /// `new MountedComponent($name, $component, $attributes, $inputProps,
    /// $extraMetadata)`; PHP's defaults are `[]` for both arrays.
    #[must_use]
    pub fn new(
        name: impl Into<Vec<u8>>,
        component: Object,
        attributes: ComponentAttributesHandle,
        input_props: Option<PhpArray>,
        extra_metadata: PhpArray,
    ) -> Self {
        Self {
            name: name.into(),
            component,
            attributes,
            input_props,
            state: Mutex::new(State {
                extra_metadata,
                provided_context: PhpArray::new(),
            }),
        }
    }

    fn state(&self) -> Result<MutexGuard<'_, State>, Error> {
        self.state.lock().map_err(|_| poisoned())
    }

    /// `getName()`.
    #[must_use]
    pub fn name(&self) -> &[u8] {
        &self.name
    }

    /// `getComponent()`.
    #[must_use]
    pub fn component(&self) -> &Object {
        &self.component
    }

    /// `getAttributes()`.
    #[must_use]
    pub const fn attributes(&self) -> &ComponentAttributesHandle {
        &self.attributes
    }

    /// `getInputProps()`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when the component was not created from input
    /// props.
    pub fn input_props(&self) -> Result<&PhpArray, Error> {
        self.input_props.as_ref().ok_or_else(|| {
            Error::exception(
                "LogicException",
                "The component was not created from input props.",
            )
        })
    }

    /// `addExtraMetadata($key, $metadata)`.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn add_extra_metadata(&self, key: &[u8], metadata: Value) -> Result<(), Error> {
        self.state()?
            .extra_metadata
            .insert(Key::from_bytes(key), metadata);
        Ok(())
    }

    /// `hasExtraMetadata($key)`.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn has_extra_metadata(&self, key: &[u8]) -> Result<bool, Error> {
        Ok(self
            .state()?
            .extra_metadata
            .contains_key(&Key::from_bytes(key)))
    }

    /// `getExtraMetadata($key)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a key that is not there.
    pub fn extra_metadata(&self, key: &[u8]) -> Result<Value, Error> {
        self.state()?
            .extra_metadata
            .get(&Key::from_bytes(key))
            .cloned()
            .ok_or_else(|| {
                Error::exception(
                    "InvalidArgumentException",
                    format!(
                        "No extra metadata for key \"{}\" found.",
                        String::from_utf8_lossy(key)
                    ),
                )
            })
    }

    /// `provide($key, $value)`.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn provide(&self, key: &[u8], value: Value) -> Result<(), Error> {
        self.state()?
            .provided_context
            .insert(Key::from_bytes(key), value);
        Ok(())
    }

    /// `hasProvided($key)`.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn has_provided(&self, key: &[u8]) -> Result<bool, Error> {
        Ok(self
            .state()?
            .provided_context
            .contains_key(&Key::from_bytes(key)))
    }

    /// `getProvided($key)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a key that is not there.
    pub fn provided(&self, key: &[u8]) -> Result<Value, Error> {
        self.state()?
            .provided_context
            .get(&Key::from_bytes(key))
            .cloned()
            .ok_or_else(|| {
                Error::exception(
                    "InvalidArgumentException",
                    format!(
                        "No provided context found for key \"{}\" in component \"{}\".",
                        String::from_utf8_lossy(key),
                        String::from_utf8_lossy(&self.name)
                    ),
                )
            })
    }

    /// A method's result for [`PhpObject::call_method`].
    fn call(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Error>> {
        let key = |method: &str| {
            string_argument(
                &format!("{CLASS}::{method}"),
                1,
                "key",
                &arguments.first().cloned().unwrap_or(Value::Null),
            )
        };
        let second = || arguments.get(1).cloned().unwrap_or(Value::Null);
        Some(match name.to_ascii_lowercase().as_str() {
            "getname" => Ok(Value::String(PhpString::from(self.name.as_slice()))),
            "getcomponent" => Ok(Value::Object(self.component.clone())),
            "getattributes" => Ok(Value::Object(self.attributes.clone())),
            "getinputprops" => self.input_props().cloned().map(Value::Array),
            "addextrametadata" => key("addExtraMetadata")
                .and_then(|k| self.add_extra_metadata(&k, second()))
                .map(|()| Value::Null),
            "hasextrametadata" => key("hasExtraMetadata")
                .and_then(|k| self.has_extra_metadata(&k))
                .map(Value::Bool),
            "getextrametadata" => key("getExtraMetadata").and_then(|k| self.extra_metadata(&k)),
            "provide" => key("provide")
                .and_then(|k| self.provide(&k, second()))
                .map(|()| Value::Null),
            "hasprovided" => key("hasProvided")
                .and_then(|k| self.has_provided(&k))
                .map(Value::Bool),
            "getprovided" => key("getProvided").and_then(|k| self.provided(&k)),
            _ => return None,
        })
    }
}

impl PhpObject for MountedComponent {
    fn class(&self) -> &str {
        CLASS
    }

    /// No public properties.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "getName",
            "getComponent",
            "getAttributes",
            "getInputProps",
            "addExtraMetadata",
            "hasExtraMetadata",
            "getExtraMetadata",
            "provide",
            "hasProvided",
            "getProvided",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.call(name, arguments)
            .map(|result| result.map_err(|e| Thrown::new(e.class(), e.message().to_vec(), 0)))
    }
}
