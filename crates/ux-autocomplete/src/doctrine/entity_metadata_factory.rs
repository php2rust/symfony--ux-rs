//! Port of `Symfony\UX\Autocomplete\Doctrine\EntityMetadataFactory`:
//! builds the `EntityMetadata` of an entity class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Doctrine/EntityMetadataFactory.php

use php_value::Thrown;

use super::doctrine_registry_wrapper::DoctrineRegistryWrapper;
use super::entity_metadata::EntityMetadata;

/// `EntityMetadataFactory::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\Doctrine\\EntityMetadataFactory";

/// `class EntityMetadataFactory`.
#[derive(Debug, Clone)]
pub struct EntityMetadataFactory {
    doctrine: DoctrineRegistryWrapper,
}

impl EntityMetadataFactory {
    /// `new EntityMetadataFactory($doctrine)`.
    #[must_use]
    pub const fn new(doctrine: DoctrineRegistryWrapper) -> Self {
        Self { doctrine }
    }

    /// `create($entityFqcn)`.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` when no entity manager has the class or the
    /// entity has a composite primary key, and what Doctrine throws.
    pub fn create(&self, entity_fqcn: &str) -> Result<EntityMetadata, Thrown> {
        let Some(entity_manager) = self.doctrine.get_manager_for_class(entity_fqcn)? else {
            return Err(Thrown::new(
                "RuntimeException",
                format!(
                    "There is no Doctrine Entity Manager defined for the \"{entity_fqcn}\" class"
                ),
                0,
            ));
        };
        let metadata = entity_manager.get_class_metadata(entity_fqcn)?;
        if metadata.read().get_identifier_field_names().len() != 1 {
            return Err(Thrown::new(
                "RuntimeException",
                format!(
                    "Autocomplete does not support Doctrine entities with composite primary keys (such as the ones used in the \"{entity_fqcn}\" entity)."
                ),
                0,
            ));
        }
        Ok(EntityMetadata::new(metadata))
    }
}
