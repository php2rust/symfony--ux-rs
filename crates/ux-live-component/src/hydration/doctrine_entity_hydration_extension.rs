//! Port of `DoctrineEntityHydrationExtension`: hydrates Doctrine
//! entities from their identifiers.
//!
//! The manager registries are what `getManagerForClass()` answers
//! ([`ManagerForClass`]); the container gives the extension the PHP
//! objects of its registry services ([`RegistryObject`]).
//!
//! Upstream: symfony/ux-live-component src/Hydration/DoctrineEntityHydrationExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "Doctrine's managers are shared objects (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_value::{Object, PhpArray, Thrown, Value};
use php2rust_doctrine_orm::entity_manager_interface::entity_manager_of;
use php2rust_doctrine_orm::object::construct;
use php2rust_doctrine_persistence::ObjectManager;
use php2rust_doctrine_persistence::php_reflection::class_exists;
use symfony_dependency_injection::service_object::call_method;
use symfony_doctrine_bridge::form::values::ObjectManagerObject;

use super::HydrationExtensionInterface;

/// `Symfony\UX\LiveComponent\Hydration\DoctrineEntityHydrationExtension`.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\Hydration\\DoctrineEntityHydrationExtension";

/// A manager registry: `ManagerRegistry::getManagerForClass($class)`.
pub trait ManagerForClass: Send + Sync {
    /// `getManagerForClass($class)`.
    ///
    /// # Errors
    ///
    /// What the registry throws.
    fn get_manager_for_class(&self, class: &str) -> Result<Option<Arc<dyn ObjectManager>>, Thrown>;
}

impl<T: php2rust_doctrine_persistence::ManagerRegistry + ?Sized> ManagerForClass for T {
    fn get_manager_for_class(&self, class: &str) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        php2rust_doctrine_persistence::ManagerRegistry::get_manager_for_class(self, class)
    }
}

/// A registry service as a PHP object: its `getManagerForClass()` method.
#[derive(Debug, Clone)]
pub struct RegistryObject(pub Value);

impl ManagerForClass for RegistryObject {
    fn get_manager_for_class(&self, class: &str) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        let manager = call_method(&self.0, "getManagerForClass", &[Value::from(class)])
            .map_err(|e| Thrown::new(e.class(), e.message(), e.code()))?;
        if manager.is_null() {
            return Ok(None);
        }
        ObjectManagerObject::manager_of(&manager).map(Some).ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "Doctrine\\Persistence\\ManagerRegistry::getManagerForClass(): Return value must be of type ?Doctrine\\Persistence\\ObjectManager, {} returned",
                    manager.debug_type()
                ),
                0,
            )
        })
    }
}

/// `iterable $managerRegistries`: read at each use, as PHP iterates it.
pub type ManagerRegistries =
    Box<dyn Fn() -> Result<Vec<Arc<dyn ManagerForClass>>, Thrown> + Send + Sync>;

/// `DoctrineEntityHydrationExtension`.
pub struct DoctrineEntityHydrationExtension {
    manager_registries: ManagerRegistries,
}

impl fmt::Debug for DoctrineEntityHydrationExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DoctrineEntityHydrationExtension")
            .finish_non_exhaustive()
    }
}

impl DoctrineEntityHydrationExtension {
    /// `new DoctrineEntityHydrationExtension($managerRegistries)`.
    #[must_use]
    pub fn new(manager_registries: ManagerRegistries) -> Self {
        Self { manager_registries }
    }

    /// `objectManagerFor($class)`.
    fn object_manager_for(&self, class: &str) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        if !class_exists(class) {
            return Ok(None);
        }

        // todo cache/warmup an array of classes that are "doctrine objects"
        for registry in (self.manager_registries)()? {
            if let Some(om) = registry.get_manager_for_class(class)? {
                return ensure_managed_object(om, class);
            }
        }

        Ok(None)
    }

    fn manager(&self, class: &str) -> Result<Arc<dyn ObjectManager>, Thrown> {
        self.object_manager_for(class)?.ok_or_else(|| {
            Thrown::new(
                "Error",
                format!("Call to a member function find() on null ({class})"),
                0,
            )
        })
    }
}

/// `ensureManagedObject($om, $class)`: the class is not embedded or a
/// mapped superclass.
fn ensure_managed_object(
    om: Arc<dyn ObjectManager>,
    class: &str,
) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
    let Some(entity_manager) = entity_manager_of(Arc::clone(&om)) else {
        // todo might need to add some checks once ODM support is added
        return Ok(Some(om));
    };

    let metadata = entity_manager.get_class_metadata(class)?;
    let is_not_entity = {
        let metadata = metadata.read();
        metadata.is_embedded_class || metadata.is_mapped_superclass
    };

    if is_not_entity {
        return Ok(None);
    }

    Ok(Some(om))
}

impl HydrationExtensionInterface for DoctrineEntityHydrationExtension {
    fn supports(&self, class_name: &str) -> bool {
        matches!(self.object_manager_for(class_name), Ok(Some(_)))
    }

    fn hydrate(&self, value: &Value, class_name: &str) -> Result<Option<Object>, Thrown> {
        // an empty array means a non-persisted entity
        // we support instantiating with no constructor args
        if let Value::Array(array) = value
            && array.is_empty()
        {
            return construct(class_name, &[]).map(Some);
        }

        // e.g. an empty string
        if !value.is_truthy() {
            return Ok(None);
        }

        // $data is a single identifier or array of identifiers
        if matches!(
            value,
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) | Value::Array(_)
        ) {
            return self.manager(class_name)?.find(class_name, value);
        }

        Err(Thrown::new(
            "InvalidArgumentException",
            format!(
                "Cannot hydrate Doctrine entity \"{class_name}\". Value of type \"{}\" is not supported.",
                value.debug_type()
            ),
            0,
        ))
    }

    fn dehydrate(&self, object: &Object) -> Result<Value, Thrown> {
        let class = object.class().to_owned();
        let id = self
            .manager(&class)?
            .get_class_metadata(&class)?
            .get_identifier_values(object)?;

        // Dehydrate ID values in case they are other entities
        let mut ids = PhpArray::new();
        for (key, value) in id.iter() {
            let value = match value {
                Value::Object(id) if self.supports(id.class()) => self.dehydrate(id)?,
                other => other.clone(),
            };
            ids.insert(key.clone(), value);
        }

        Ok(match ids.len() {
            // a non-persisted entity
            0 => Value::Array(PhpArray::new()),
            1 => ids
                .iter()
                .next()
                .map_or_else(Value::default, |(_, id)| id.clone()),
            // composite id
            _ => Value::Array(ids),
        })
    }
}
