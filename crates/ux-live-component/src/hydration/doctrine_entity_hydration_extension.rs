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

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use php_value::ops::to_string;
use php_value::{Object, PhpArray, Thrown, Value};
use php2rust_doctrine_orm::entity_manager_interface::entity_manager_of;
use php2rust_doctrine_orm::object::construct;
use php2rust_doctrine_persistence::ObjectManager;
use php2rust_doctrine_persistence::mapping::mapping_exception::is_mapping_exception;
use php2rust_doctrine_persistence::php_reflection::{class_exists, interface_exists};
use symfony_dependency_injection::service_object::call_method;
use symfony_doctrine_bridge::form::values::ObjectManagerObject;
use symfony_serializer::normalizer::uid_normalizer::ABSTRACT_UID;

use super::HydrationExtensionInterface;
use crate::exception::hydration_exception;

/// `Symfony\UX\LiveComponent\Hydration\DoctrineEntityHydrationExtension`.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\Hydration\\DoctrineEntityHydrationExtension";

/// A manager registry: `ManagerRegistry::getManagerForClass($class)` and
/// `getManagers()`.
pub trait ManagerForClass: Send + Sync {
    /// `getManagerForClass($class)`.
    ///
    /// # Errors
    ///
    /// What the registry throws.
    fn get_manager_for_class(&self, class: &str) -> Result<Option<Arc<dyn ObjectManager>>, Thrown>;

    /// `getManagers()`.
    ///
    /// # Errors
    ///
    /// What the registry throws.
    fn get_managers(&self) -> Result<Vec<Arc<dyn ObjectManager>>, Thrown>;
}

impl<T: php2rust_doctrine_persistence::ManagerRegistry + ?Sized> ManagerForClass for T {
    fn get_manager_for_class(&self, class: &str) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        php2rust_doctrine_persistence::ManagerRegistry::get_manager_for_class(self, class)
    }

    fn get_managers(&self) -> Result<Vec<Arc<dyn ObjectManager>>, Thrown> {
        let managers = php2rust_doctrine_persistence::ManagerRegistry::get_managers(self)?;
        Ok(managers.into_iter().map(|(_, manager)| manager).collect())
    }
}

/// A registry service as a PHP object: its `getManagerForClass()` and
/// `getManagers()` methods.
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

    fn get_managers(&self) -> Result<Vec<Arc<dyn ObjectManager>>, Thrown> {
        let managers = call_method(&self.0, "getManagers", &[])
            .map_err(|e| Thrown::new(e.class(), e.message(), e.code()))?;
        let Value::Array(managers) = managers else {
            return Ok(Vec::new());
        };
        managers
            .values()
            .map(|manager| {
                ObjectManagerObject::manager_of(manager).ok_or_else(|| {
                    Thrown::new(
                        "TypeError",
                        format!(
                            "An object manager was expected, {} given.",
                            manager.debug_type()
                        ),
                        0,
                    )
                })
            })
            .collect()
    }
}

/// `iterable $managerRegistries`: read at each use, as PHP iterates it.
pub type ManagerRegistries =
    Box<dyn Fn() -> Result<Vec<Arc<dyn ManagerForClass>>, Thrown> + Send + Sync>;

/// `DoctrineEntityHydrationExtension`.
pub struct DoctrineEntityHydrationExtension {
    manager_registries: ManagerRegistries,
    /// `$objectManagers`: Doctrine does not keep what
    /// `getManagerForClass()` finds, which every (de)hydration needs.
    object_managers: Mutex<HashMap<String, Option<Arc<dyn ObjectManager>>>>,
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
        Self {
            manager_registries,
            object_managers: Mutex::default(),
        }
    }

    /// `objectManagerFor($class)`.
    fn object_manager_for(&self, class: &str) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        let known = self
            .object_managers
            .lock()
            .ok()
            .and_then(|managers| managers.get(class).cloned());
        if let Some(manager) = known {
            return Ok(manager);
        }

        // the lookup runs without the lock: it can come back here
        let manager = self.look_up_object_manager(class)?;
        if let Ok(mut managers) = self.object_managers.lock() {
            managers.insert(class.to_owned(), manager.clone());
        }
        Ok(manager)
    }

    /// `lookUpObjectManager($class)`.
    fn look_up_object_manager(
        &self,
        class: &str,
    ) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        let is_interface = interface_exists(class);
        if !is_interface && !class_exists(class) {
            return Ok(None);
        }

        for registry in (self.manager_registries)()? {
            if let Some(om) = registry.get_manager_for_class(class)? {
                return ensure_managed_object(om, class);
            }

            // an interface mapped with "resolve_target_entities" belongs to the
            // manager that resolves its metadata
            if is_interface {
                for om in registry.get_managers()? {
                    match om.get_class_metadata(class) {
                        Ok(_) => return ensure_managed_object(om, class),
                        Err(e) if is_mapping_exception(&e) => {}
                        Err(e) => return Err(e),
                    }
                }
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
            let class = self
                .manager(class_name)?
                .get_class_metadata(class_name)?
                .get_name();
            return construct(&class, &[]).map(Some);
        }

        // e.g. an empty string
        if !value.is_truthy() {
            return Ok(None);
        }

        // Doctrine turns a list into an "IN ()" condition, which would load every
        // matching entity
        if let Value::Array(identifiers) = value
            && identifiers.values().any(|id| matches!(id, Value::Array(_)))
        {
            return Err(hydration_exception(format!(
                "Invalid identifier sent for entity \"{class_name}\"."
            )));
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

        // Dehydrate ID values in case they are other entities or UIDs
        let mut ids = PhpArray::new();
        for (key, value) in id.iter() {
            let value = match value {
                Value::Object(id) if id.instance_of(ABSTRACT_UID) => {
                    Value::String(to_string(value)?)
                }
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

    /// `dehydrateForFingerprint($object)`: the fields of an entity and the
    /// identifier of its to-one associations, which do not depend on what
    /// the entity manager has loaded.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the lock is held while the fields are read"
    )]
    fn dehydrate_for_fingerprint(&self, object: &Object) -> Result<Option<Value>, Thrown> {
        let om = self.manager(object.class())?;
        let metadata = om.get_class_metadata(object.class())?;
        let name = Value::from(metadata.get_name());

        let Some(entity_manager) = entity_manager_of(Arc::clone(&om)) else {
            return Ok(Some(Value::Array(PhpArray::list([
                name,
                self.dehydrate(object)?,
            ]))));
        };

        // reading the fields of a lazy object doesn't initialize it
        om.initialize_object(object)?;

        let metadata = entity_manager.get_class_metadata(object.class())?;
        let (fields, targets) = {
            let metadata = metadata.read();
            let mut fields = PhpArray::new();
            for field in metadata.get_field_names() {
                let value = metadata.get_field_value(object, &field)?;
                fields.insert(field.as_str(), value);
            }
            let mut targets = Vec::new();
            for association in metadata.get_association_names() {
                if metadata.is_single_valued_association(&association)
                    && !metadata.is_association_inverse_side(&association)
                {
                    let target = metadata.get_field_value(object, &association)?;
                    targets.push((association, target));
                }
            }
            (fields, targets)
        };

        let mut data = fields;
        for (association, target) in targets {
            let identifier = match &target {
                Value::Object(target) => self.dehydrate(target)?,
                _ => Value::Null,
            };
            data.insert(association.as_str(), identifier);
        }

        Ok(Some(Value::Array(PhpArray::list([
            name,
            Value::Array(data),
        ]))))
    }
}
