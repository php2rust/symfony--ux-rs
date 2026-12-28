//! Port of `Symfony\UX\LiveComponent\Metadata\LivePropMetadata`: a live
//! prop of a component class (its name, `#[LiveProp]` and type).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Metadata/LivePropMetadata.php

use php_value::deep_clone::{DeepCloner, NotInstantiable};
use php_value::value::{debug_class_name, new_object};
use php_value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_type_info::Type;

use crate::attribute::live_prop::{CLASS as LIVE_PROP, LiveProp};
use crate::metadata::url_mapping::UrlMapping;

/// `final class LivePropMetadata`.
#[derive(Debug, Clone, PartialEq)]
pub struct LivePropMetadata {
    name: String,
    live_prop: LiveProp,
    ty: Option<Type>,
}

/// `LivePropMetadata` as the PHP object that a cache pool keeps.
impl PhpObject for LivePropMetadata {
    fn class(&self) -> &'static str {
        "Symfony\\UX\\LiveComponent\\Metadata\\LivePropMetadata"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// The metadata does not change: a cache pool in memory keeps a copy.
    fn deep_clone(&self, _cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        Ok(new_object(self.clone()))
    }
}

impl LivePropMetadata {
    /// `new LivePropMetadata($name, $liveProp, $type)`.
    #[must_use]
    pub fn new(name: &str, live_prop: LiveProp, ty: Option<Type>) -> Self {
        Self {
            name: name.to_owned(),
            live_prop,
            ty,
        }
    }

    /// `getName()`.
    #[must_use]
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `getType()`.
    #[must_use]
    pub const fn get_type(&self) -> Option<&Type> {
        self.ty.as_ref()
    }

    /// The `#[LiveProp]`.
    #[must_use]
    pub const fn live_prop(&self) -> &LiveProp {
        &self.live_prop
    }

    /// `urlMapping()`.
    #[must_use]
    pub const fn url_mapping(&self) -> Option<&UrlMapping> {
        self.live_prop.url()
    }

    /// `calculateFieldName($component, $fallback)`.
    ///
    /// # Errors
    ///
    /// What `LiveProp::calculateFieldName()` throws.
    pub fn calculate_field_name(
        &self,
        component: &dyn PhpObject,
        fallback: &str,
    ) -> Result<String, Thrown> {
        self.live_prop.calculate_field_name(component, fallback)
    }

    /// `writablePaths()`.
    #[must_use]
    pub fn writable_paths(&self) -> Vec<String> {
        self.live_prop.writable_paths()
    }

    /// `hydrateMethod()`.
    #[must_use]
    pub fn hydrate_method(&self) -> Option<&str> {
        self.live_prop.hydrate_method()
    }

    /// `dehydrateMethod()`.
    #[must_use]
    pub fn dehydrate_method(&self) -> Option<&str> {
        self.live_prop.dehydrate_method()
    }

    /// `isIdentityWritable()`.
    #[must_use]
    pub fn is_identity_writable(&self) -> bool {
        self.live_prop.is_identity_writable()
    }

    /// `acceptUpdatesFromParent()`.
    #[must_use]
    pub const fn accept_updates_from_parent(&self) -> bool {
        self.live_prop.accept_updates_from_parent()
    }

    /// `useSerializerForHydration()`.
    #[must_use]
    pub const fn use_serializer_for_hydration(&self) -> bool {
        self.live_prop.use_serializer_for_hydration()
    }

    /// `serializationContext()`.
    #[must_use]
    pub const fn serialization_context(&self) -> &PhpArray {
        self.live_prop.serialization_context()
    }

    /// `getFormat()`.
    #[must_use]
    pub fn get_format(&self) -> Option<&str> {
        self.live_prop.format()
    }

    /// `onUpdated()`.
    #[must_use]
    pub const fn on_updated(&self) -> &Value {
        self.live_prop.on_updated()
    }

    /// `hasModifier()`.
    #[must_use]
    pub fn has_modifier(&self) -> bool {
        self.live_prop.modifier().is_some()
    }

    /// `withModifier($component)`: the metadata with the `LiveProp` the
    /// component's `modifier` method returns.
    ///
    /// # Errors
    ///
    /// Upstream's `LogicException` when the method does not exist or does
    /// not return a `LiveProp`, and what the method throws.
    pub fn with_modifier(&self, component: Option<&Object>) -> Result<Self, Thrown> {
        let Some(component) = component else {
            return Ok(self.clone());
        };
        let Some(modifier) = self.live_prop.modifier() else {
            return Ok(self.clone());
        };

        // method_exists()
        let exists = component
            .methods()
            .iter()
            .any(|method| method.eq_ignore_ascii_case(modifier));
        let class = component.class();
        if !exists {
            return Err(Thrown::new(
                "LogicException",
                format!(
                    "Method \"{class}::{modifier}()\" given in LiveProp \"modifier\" does not exist."
                ),
                0,
            ));
        }

        let arguments = [
            Value::Object(new_object(self.live_prop.clone())),
            Value::from(self.name.as_str()),
        ];
        let returned = component
            .call_method(modifier, &arguments)
            .unwrap_or_else(|| {
                Err(Thrown::new(
                    "Error",
                    format!(
                        "Call to undefined method {}::{modifier}()",
                        debug_class_name(class)
                    ),
                    0,
                ))
            })?;
        let live_prop = match &returned {
            Value::Object(object) => object.downcast_ref::<LiveProp>().cloned(),
            _ => None,
        };
        let Some(live_prop) = live_prop else {
            return Err(Thrown::new(
                "LogicException",
                format!(
                    "Method \"{class}::{modifier}()\" should return an instance of \"{LIVE_PROP}\" (given: \"{}\").",
                    returned.debug_type()
                ),
                0,
            ));
        };

        let mut clone = self.clone();
        clone.live_prop = live_prop;
        Ok(clone)
    }
}
