//! Port of `Symfony\UX\LiveComponent\Util\LivePropWriter`: writes the props
//! of a component without calling a `LiveAction` as their mutator.
//!
//! Called as a mutator, an action would skip the checks of its controller,
//! like `#[IsGranted]`.
//!
//! The class's memory of the mutators and accessors it looked up is not
//! kept: it only saves time.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Util/LivePropWriter.php

use std::fmt;

use php_value::reflection::engine;
use php_value::{Object, PhpString, Thrown, Value};
use symfony_property_access::exception::{Class as AccessClass, Error as AccessError};
use symfony_property_access::{PathArg, PropertyAccessorInterface};
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_property_info::extractor::reflection_extractor::{
    ALLOW_MAGIC_GET, ALLOW_MAGIC_SET, ALLOW_PUBLIC,
};
use symfony_property_info::{Context, ReadType};
use symfony_ux_twig_component::component_factory::{
    ComponentFactory, is_live_action, set_property_value,
};

/// `final class LivePropWriter`, over a borrowed property accessor.
#[derive(Clone, Copy)]
pub struct LivePropWriter<'a> {
    property_accessor: &'a dyn PropertyAccessorInterface,
}

impl fmt::Debug for LivePropWriter<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LivePropWriter")
    }
}

/// An exception that is not one of property-access.
fn php(thrown: Thrown) -> AccessError {
    let message = thrown.message.to_string_lossy().into_owned();
    AccessError::new(AccessClass::Php(thrown), message)
}

/// What the component factory's functions throw, as the property-access
/// exception it is.
fn access_error(error: &twig::Error) -> AccessError {
    let message = String::from_utf8_lossy(error.message()).into_owned();
    match error.class() {
        "Symfony\\Component\\PropertyAccess\\Exception\\NoSuchPropertyException" => {
            AccessError::new(AccessClass::NoSuchProperty, message)
        }
        "Symfony\\Component\\PropertyAccess\\Exception\\InvalidArgumentException" => {
            AccessError::new(AccessClass::InvalidArgument, message)
        }
        class => php(Thrown::new(class, PhpString::from(error.message()), 0)),
    }
}

impl<'a> LivePropWriter<'a> {
    /// `new LivePropWriter($propertyAccessor)`.
    #[must_use]
    pub const fn new(property_accessor: &'a dyn PropertyAccessorInterface) -> Self {
        Self { property_accessor }
    }

    /// `write($component, $property, $value)`.
    ///
    /// # Errors
    ///
    /// What the property accessor throws; `NoSuchPropertyException` when
    /// the mutator is an action and there is no such property, and
    /// `InvalidArgumentException` when the property does not take the
    /// value.
    pub fn write(
        &self,
        component: &Object,
        property: &str,
        value: Value,
    ) -> Result<(), AccessError> {
        if ComponentFactory::is_written_by_live_action(component, property, &value)
            .map_err(|e| access_error(&e))?
        {
            return set_property_value(component, property, &value).map_err(|e| access_error(&e));
        }

        self.property_accessor.set_value(
            &mut Value::Object(component.clone()),
            PathArg::String(property),
            value,
        )
    }

    /// `read($component, $property)`.
    ///
    /// # Errors
    ///
    /// What the property accessor throws; `NoSuchPropertyException` when
    /// the accessor is an action and there is no such property, and
    /// `UninitializedPropertyException` when it has no value.
    pub fn read(&self, component: &Object, property: &str) -> Result<Value, AccessError> {
        if !is_read_by_live_action(component, property)? {
            return self
                .property_accessor
                .get_value(&Value::Object(component.clone()), PathArg::String(property));
        }

        let class = component.class();
        let Some(info) = component
            .class_info()
            .and_then(|class| class.get_property(property))
        else {
            return Err(AccessError::new(
                AccessClass::NoSuchProperty,
                format!(
                    "Cannot read property \"{property}\" of \"{class}\": its accessor is a LiveAction."
                ),
            ));
        };

        if info.is_public() && (info.hooks.has_get() || info.is_virtual()) {
            return engine::read_property(component, property).map_err(php);
        }
        // reflection reads a private or protected property too
        let value = match component.property_store() {
            Some(store) => store.get(property),
            None => component.try_property(property.as_bytes()).map_err(php)?,
        };
        value.ok_or_else(|| {
            AccessError::new(
                AccessClass::UninitializedProperty,
                format!("The property \"{class}::${property}\" is not initialized."),
            )
        })
    }
}

/// `isReadByLiveAction($component, $property)`: whether the property
/// accessor would call a `LiveAction` to read the property.
fn is_read_by_live_action(component: &Object, property: &str) -> Result<bool, AccessError> {
    let Some(class) = component.class_info() else {
        return Ok(false);
    };
    let extractor = ReflectionExtractor::new(
        Some(Vec::new()),
        None,
        None,
        false,
        ALLOW_PUBLIC,
        None,
        ALLOW_MAGIC_GET | ALLOW_MAGIC_SET,
    );
    let read_info = extractor
        .read_info(
            class,
            property,
            &Context {
                enable_getter_setter_extraction: Some(true),
                ..Context::default()
            },
        )
        .map_err(|e| php(Thrown::new(e.class().to_owned(), e.message(), 0)))?;
    let Some(read_info) = read_info.filter(|info| matches!(info.get_type(), ReadType::Method))
    else {
        return Ok(false);
    };

    is_live_action(component.class(), read_info.get_name()).map_err(|e| access_error(&e))
}
