//! Port of `Symfony\UX\Turbo\Broadcaster\IdAccessor`: the identifier of
//! an entity, from Doctrine's metadata or its `id` property.
//!
//! PHP makes a property accessor when none is given and
//! symfony/property-access is installed: here it always is.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Broadcaster/IdAccessor.php

#![expect(
    clippy::disallowed_types,
    reason = "the accessors are shared, as the container shares them"
)]

use std::fmt;
use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_property_access::PropertyAccess;
use symfony_property_access::property_accessor::PropertyAccessorInterface;

#[cfg(feature = "doctrine-orm")]
pub use super::doctrine_ids::{ManagerRegistry, get_identifier_values};
pub use crate::classes::ID_ACCESSOR as CLASS;
use crate::error::{Error, Result};

/// A shared property accessor.
pub type SharedPropertyAccessor = Arc<dyn PropertyAccessorInterface + Send + Sync>;

/// `class IdAccessor`.
#[derive(Clone)]
pub struct IdAccessor {
    property_accessor: Option<SharedPropertyAccessor>,
    #[cfg(feature = "doctrine-orm")]
    doctrine: Option<Arc<dyn ManagerRegistry>>,
}

impl fmt::Debug for IdAccessor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IdAccessor").finish_non_exhaustive()
    }
}

impl Default for IdAccessor {
    /// `new IdAccessor()`.
    fn default() -> Self {
        Self::new(None)
    }
}

/// `(array) $value`.
fn to_array(value: Value) -> PhpArray {
    match value {
        Value::Null => PhpArray::new(),
        Value::Array(array) => array,
        Value::Object(object) => object.properties(),
        scalar => PhpArray::list([scalar]),
    }
}

impl IdAccessor {
    /// `new IdAccessor($propertyAccessor)`: a property accessor of
    /// `PropertyAccess::createPropertyAccessor()` when none is given.
    #[must_use]
    pub fn new(property_accessor: Option<SharedPropertyAccessor>) -> Self {
        Self {
            property_accessor: Some(property_accessor.unwrap_or_else(|| {
                Arc::new(PropertyAccess::create_property_accessor()) as SharedPropertyAccessor
            })),
            #[cfg(feature = "doctrine-orm")]
            doctrine: None,
        }
    }

    /// `new IdAccessor($propertyAccessor, $doctrine)`.
    #[cfg(feature = "doctrine-orm")]
    #[must_use]
    pub fn with_doctrine(
        property_accessor: Option<SharedPropertyAccessor>,
        doctrine: Option<Arc<dyn ManagerRegistry>>,
    ) -> Self {
        Self {
            doctrine,
            ..Self::new(property_accessor)
        }
    }

    /// `getEntityId($entity)`: the identifier values of a Doctrine
    /// entity, else the `id` property as an array; `None` without either.
    ///
    /// # Errors
    ///
    /// The property accessor's and Doctrine's errors.
    pub fn get_entity_id(&self, entity: &Value) -> Result<Option<PhpArray>> {
        #[cfg(feature = "doctrine-orm")]
        if let Some(doctrine) = &self.doctrine
            && let Some(class) = entity.as_object().map(|o| o.class().to_owned())
            && let Some(em) = doctrine.get_manager_for_class(&class)?
        {
            return get_identifier_values(&em, entity).map(Some);
        }

        let Some(property_accessor) = &self.property_accessor else {
            return Ok(None);
        };
        let id = property_accessor
            .get_value(entity, "id".into())
            .map_err(|e| Error::new(e.class_name(), e.message))?;
        Ok(Some(to_array(id)))
    }
}
