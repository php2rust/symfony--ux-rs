//! The hydration extension services: their PHP objects, the lazy list
//! that the hydrator service gets, and the constructor of
//! `DoctrineEntityHydrationExtension`.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "a service is shared by the container and the services that get it (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::ClassRegistry;

use crate::hydration::HydrationExtensionInterface;

/// `HydrationExtensionInterface`.
const INTERFACE: &str = "Symfony\\UX\\LiveComponent\\Hydration\\HydrationExtensionInterface";

/// A hydration extension service.
pub struct HydrationExtensionObject {
    class: String,
    inner: Arc<dyn HydrationExtensionInterface + Send + Sync>,
}

impl fmt::Debug for HydrationExtensionObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HydrationExtensionObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl HydrationExtensionObject {
    /// The service of `extension`.
    #[must_use]
    pub fn value(
        class: impl Into<String>,
        extension: Arc<dyn HydrationExtensionInterface + Send + Sync>,
    ) -> Value {
        Value::new_object(Self {
            class: class.into(),
            inner: extension,
        })
    }

    /// The extension a service holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<dyn HydrationExtensionInterface + Send + Sync>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.inner))
    }
}

impl PhpObject for HydrationExtensionObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(INTERFACE)
    }
}

/// The values of an iterable argument (an array or a
/// `RewindableGenerator`).
#[expect(
    clippy::option_if_let_else,
    reason = "two long arms read better as a match"
)]
fn iterable_values(iterable: &Value) -> Result<Vec<Value>, Thrown> {
    match iterable {
        Value::Array(array) => Ok(array.iter().map(|(_, value)| value.clone()).collect()),
        Value::Object(object) => match object.downcast_ref::<RewindableGenerator>() {
            Some(generator) => generator
                .get_iterator()
                .map(|pair| {
                    pair.map(|(_, value)| value)
                        .map_err(|e| Thrown::new(e.class(), e.message(), e.code()))
                })
                .collect(),
            None => Err(Thrown::new(
                "TypeError",
                format!("An iterable was expected, {} given.", iterable.debug_type()),
                0,
            )),
        },
        Value::Null => Ok(Vec::new()),
        other => Err(Thrown::new(
            "TypeError",
            format!("An iterable was expected, {} given.", other.debug_type()),
            0,
        )),
    }
}

/// The hydrator's `iterable $hydrationExtensions`: the services, made
/// when the hydrator first needs them (never while the container builds
/// the hydrator).
pub struct LazyHydrationExtensions {
    extensions: Value,
}

impl LazyHydrationExtensions {
    /// The extensions of the iterable `extensions`.
    #[must_use]
    pub const fn new(extensions: Value) -> Self {
        Self { extensions }
    }

    fn extensions(
        &self,
    ) -> Result<Vec<Arc<dyn HydrationExtensionInterface + Send + Sync>>, Thrown> {
        iterable_values(&self.extensions)?
            .iter()
            .map(|value| {
                HydrationExtensionObject::of(value).ok_or_else(|| {
                    Thrown::new(
                        "TypeError",
                        format!(
                            "A {INTERFACE} service was expected, {} given.",
                            value.debug_type()
                        ),
                        0,
                    )
                })
            })
            .collect()
    }

    /// The first extension that supports `class_name`.
    fn supporting(
        &self,
        class_name: &str,
    ) -> Result<Option<Arc<dyn HydrationExtensionInterface + Send + Sync>>, Thrown> {
        Ok(self
            .extensions()?
            .into_iter()
            .find(|extension| extension.supports(class_name)))
    }
}

impl HydrationExtensionInterface for LazyHydrationExtensions {
    fn supports(&self, class_name: &str) -> bool {
        matches!(self.supporting(class_name), Ok(Some(_)))
    }

    fn hydrate(&self, value: &Value, class_name: &str) -> Result<Option<Object>, Thrown> {
        self.supporting(class_name)?
            .map_or(Ok(None), |extension| extension.hydrate(value, class_name))
    }

    fn dehydrate(&self, object: &Object) -> Result<Value, Thrown> {
        self.supporting(object.class())?
            .map_or(Ok(Value::Null), |extension| extension.dehydrate(object))
    }

    fn dehydrate_for_fingerprint(&self, object: &Object) -> Result<Option<Value>, Thrown> {
        self.supporting(object.class())?
            .map_or(Ok(None), |extension| {
                extension.dehydrate_for_fingerprint(object)
            })
    }
}

/// Declares to `registry` the constructors of the extension services.
#[cfg(feature = "doctrine-orm")]
pub fn register_classes(registry: &mut ClassRegistry) {
    doctrine::register_class(registry);
}

/// Declares nothing: the one extension service needs Doctrine
/// (feature `doctrine-orm`).
#[cfg(not(feature = "doctrine-orm"))]
pub const fn register_classes(_: &mut ClassRegistry) {}

/// The `DoctrineEntityHydrationExtension` service.
#[cfg(feature = "doctrine-orm")]
mod doctrine {
    use std::sync::Arc;

    use php_value::{Key, PhpArray, Value};
    use symfony_dependency_injection::Result as DiResult;
    use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

    use super::{HydrationExtensionObject, iterable_values};
    use crate::hydration::doctrine_entity_hydration_extension::{
        CLASS, DoctrineEntityHydrationExtension, ManagerForClass, RegistryObject,
    };

    pub(super) fn register_class(registry: &mut ClassRegistry) {
        let metadata = registry
            .class(CLASS)
            .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
            .with_constructor(extension);
        registry.add_class(metadata);
    }

    /// `new DoctrineEntityHydrationExtension($managerRegistries)`.
    #[expect(clippy::unnecessary_wraps, reason = "the DI constructor signature")]
    fn extension(arguments: &PhpArray) -> DiResult<Value> {
        let registries = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
        let extension = DoctrineEntityHydrationExtension::new(Box::new(move || {
            Ok(iterable_values(&registries)?
                .into_iter()
                .map(|registry| Arc::new(RegistryObject(registry)) as Arc<dyn ManagerForClass>)
                .collect())
        }));
        Ok(HydrationExtensionObject::value(CLASS, Arc::new(extension)))
    }
}
