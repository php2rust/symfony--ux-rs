//! The Doctrine side of `IdAccessor`: `ManagerRegistry::getManagerForClass()`
//! and `IdAccessor::getIdentifierValues()`, which `BroadcastListener`
//! also calls.
//!
//! PHP types the manager as doctrine/persistence's `ObjectManager`; here
//! it is the ORM's entity manager, the one manager the port has.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Broadcaster/IdAccessor.php

#![expect(
    clippy::disallowed_types,
    reason = "the entity manager is shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::ops::to_string;
use php_value::{PhpArray, PhpString, Thrown, Value};
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;

use crate::error::{Error, Result};

/// A shared entity manager.
pub type SharedEntityManager = Arc<dyn EntityManagerInterface>;

/// doctrine/persistence's `ManagerRegistry`, as far as `IdAccessor` uses
/// it.
pub trait ManagerRegistry: Send + Sync {
    /// `getManagerForClass($class)`.
    ///
    /// # Errors
    ///
    /// What the registry throws.
    fn get_manager_for_class(&self, class: &str) -> Result<Option<SharedEntityManager>>;
}

/// A thrown PHP exception, as this crate's error.
#[must_use]
pub fn thrown(error: &Thrown) -> Error {
    Error::new(error.class.clone(), error.message.to_string_lossy())
}

/// `IdAccessor::getIdentifierValues($em, $entity)`: the identifier values
/// of the entity.
///
/// An identifier that is an association is replaced by the identifier of
/// the entity it points to (its values joined with `-`).
///
/// # Errors
///
/// A value that is not an object, and Doctrine's errors.
pub fn get_identifier_values(em: &SharedEntityManager, entity: &Value) -> Result<PhpArray> {
    let Some(object) = entity.as_object() else {
        return Err(Error::new(
            "TypeError",
            format!(
                "Symfony\\UX\\Turbo\\Broadcaster\\IdAccessor::getIdentifierValues(): Argument #2 ($entity) must be of type object, {} given",
                entity.debug_type()
            ),
        ));
    };
    let metadata = em
        .get_class_metadata(object.class())
        .map_err(|e| thrown(&e))?;
    let (mut id, associations) = {
        let info = metadata.read();
        let id = info.get_identifier_values(object).map_err(|e| thrown(&e))?;
        let associations: Vec<bool> = id
            .keys()
            .map(|field| info.has_association(&String::from_utf8_lossy(&field.bytes())))
            .collect();
        drop(info);
        (id, associations)
    };

    let fields: Vec<_> = id.keys().cloned().collect();
    for (field, is_association) in fields.into_iter().zip(associations) {
        if !is_association {
            continue;
        }
        let value = id.get(&field).cloned().unwrap_or_default();
        let values = get_identifier_values(em, &value)?;
        id.insert(field, Value::String(implode("-", &values)?));
    }

    Ok(id)
}

/// `implode($separator, $values)`.
fn implode(separator: &str, values: &PhpArray) -> Result<PhpString> {
    let mut joined = Vec::new();
    for (i, value) in values.values().enumerate() {
        if i > 0 {
            joined.extend_from_slice(separator.as_bytes());
        }
        joined.extend_from_slice(to_string(value).map_err(|e| thrown(&e))?.as_bytes());
    }
    Ok(PhpString::from(joined))
}
