//! Port of `Symfony\UX\Autocomplete\Doctrine\EntityMetadata`: the parts of
//! an entity's Doctrine `ClassMetadata` that the search uses.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Doctrine/EntityMetadata.php

#![expect(
    clippy::disallowed_types,
    reason = "the ORM shares class metadata as Arc<ClassMetadata>"
)]

use std::sync::Arc;

use php_value::{Key, Object, PhpArray, PhpString, Thrown, Value};
use php2rust_doctrine_orm::mapping::AssociationMapping;
use php2rust_doctrine_orm::mapping::class_metadata::ClassMetadata;

/// `EntityMetadata::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\Doctrine\\EntityMetadata";

/// `class EntityMetadata`.
#[derive(Debug, Clone)]
pub struct EntityMetadata {
    metadata: Arc<ClassMetadata>,
}

impl EntityMetadata {
    /// `new EntityMetadata($metadata)`.
    #[must_use]
    pub const fn new(metadata: Arc<ClassMetadata>) -> Self {
        Self { metadata }
    }

    /// `getAllPropertyNames()`: the mapped field names.
    #[must_use]
    pub fn get_all_property_names(&self) -> Vec<String> {
        self.metadata.read().get_field_names()
    }

    /// `isAssociation($propertyName)`.
    #[must_use]
    pub fn is_association(&self, property_name: &str) -> bool {
        self.metadata
            .read()
            .association_mappings
            .contains_key(property_name)
            || (property_name.contains('.') && !self.is_embedded_class_property(property_name))
    }

    /// `isEmbeddedClassProperty($propertyName)`.
    #[must_use]
    pub fn is_embedded_class_property(&self, property_name: &str) -> bool {
        let first = property_name
            .split_once('.')
            .map_or(property_name, |(first, _)| first);
        self.metadata.read().embedded_classes.contains_key(first)
    }

    /// `getFieldMetadata($propertyName)`: the field mapping as an array.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the field does not exist.
    pub fn get_field_metadata(&self, property_name: &str) -> Result<PhpArray, Thrown> {
        let info = self.metadata.read();
        info.field_mappings.get(property_name).map_or_else(
            || Err(no_field(property_name, info.get_name())),
            |mapping| Ok(mapping.to_array()),
        )
    }

    /// `getAssociationMetadata($propertyName)`: the association mapping
    /// as an array.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the association does not
    /// exist.
    pub fn get_association_metadata(&self, property_name: &str) -> Result<PhpArray, Thrown> {
        let info = self.metadata.read();
        info.association_mappings.get(property_name).map_or_else(
            || Err(no_field(property_name, info.get_name())),
            AssociationMapping::to_array,
        )
    }

    /// `getPropertyDataType($propertyName)`: the field's `type`, else the
    /// association's `type` (an int in PHP, cast to string by the return
    /// type).
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the property is neither a field
    /// nor an association.
    pub fn get_property_data_type(&self, property_name: &str) -> Result<String, Thrown> {
        let has_field = self
            .metadata
            .read()
            .field_mappings
            .contains_key(property_name);
        let metadata = if has_field {
            self.get_field_metadata(property_name)?
        } else {
            self.get_association_metadata(property_name)?
        };
        Ok(metadata
            .get(&Key::from("type"))
            .and_then(Value::to_php_string)
            .map_or_default(|s| s.to_string_lossy().into_owned()))
    }

    /// `hasField($propertyName)`.
    #[must_use]
    pub fn has_field(&self, property_name: &str) -> bool {
        self.metadata.read().has_field(property_name)
    }

    /// `getIdentifierFieldNames()`.
    #[must_use]
    pub fn get_identifier_field_names(&self) -> Vec<String> {
        self.metadata.read().get_identifier_field_names().to_vec()
    }

    /// `getIdValue($entity)`: `current($metadata->getIdentifierValues($entity))`,
    /// coerced to the `string` return type.
    ///
    /// # Errors
    ///
    /// What `getIdentifierValues()` throws, and a `TypeError` when the
    /// id is not a string, a scalar or a `\Stringable` object.
    pub fn get_id_value(&self, entity: &Object) -> Result<PhpString, Thrown> {
        let values = self.metadata.read().get_identifier_values(entity)?;
        // `current([])` is `false`, which becomes "".
        let Some((_, value)) = values.first() else {
            return Ok(PhpString::default());
        };
        value.to_php_string_or_stringable().ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "{CLASS}::getIdValue(): Return value must be of type string, {} returned",
                    value.debug_type()
                ),
                0,
            )
        })
    }
}

/// The `InvalidArgumentException` for a missing field or association.
fn no_field(property_name: &str, entity: &str) -> Thrown {
    Thrown::new(
        "InvalidArgumentException",
        format!("The \"{property_name}\" field does not exist in the \"{entity}\" entity."),
        0,
    )
}
