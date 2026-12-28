//! Port of `Symfony\UX\LiveComponent\LiveCollectionTrait`: the live
//! actions that add and remove an item of a collection field of a
//! component's form values.
//!
//! A component gives its `$formName` and `$formValues` (the
//! `ComponentWithFormTrait` part, a
//! [`crate::component_with_form_trait::FormState`]) through
//! [`LiveCollectionTrait::form_name`] and
//! [`LiveCollectionTrait::form_values_mut`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/LiveCollectionTrait.php

use std::cmp::Ordering;
use std::mem;

use php_value::ops::{add, compare};
use php_value::{Key, PhpArray, Thrown, Value};
use symfony_property_access::exception::Error as PropertyAccessError;
use symfony_property_access::{PathArg, PropertyAccessorInterface};

/// What the actions throw.
#[derive(Debug)]
pub enum Error {
    /// A property access exception.
    PropertyAccess(PropertyAccessError),
    /// A PHP error (`max($usedKeys) + 1` on a key that is not a
    /// number).
    Thrown(Thrown),
}

impl From<PropertyAccessError> for Error {
    fn from(error: PropertyAccessError) -> Self {
        Self::PropertyAccess(error)
    }
}

/// `trait LiveCollectionTrait`.
pub trait LiveCollectionTrait {
    /// `$this->formName`.
    fn form_name(&self) -> &str;

    /// `$this->formValues`.
    fn form_values_mut(&mut self) -> &mut PhpArray;

    /// `#[LiveProp] public array $liveCollectionRemovedKeys`: the indexes
    /// removed from each collection, so an added item never takes one: the
    /// form would bind it to the item removed at that index.
    fn live_collection_removed_keys_mut(&mut self) -> &mut PhpArray;

    /// `#[LiveAction] addCollectionItem($propertyAccessor, $name)`: an
    /// empty item after the largest index, removed ones included (an empty
    /// array when the collection is not one).
    ///
    /// # Errors
    ///
    /// What the property accessor throws, or the `TypeError` of
    /// `max($usedKeys) + 1`.
    fn add_collection_item(
        &mut self,
        property_accessor: &dyn PropertyAccessorInterface,
        name: &str,
    ) -> Result<(), Error> {
        let property_path = field_name_to_property_path(name, self.form_name());
        let removed_keys = match self
            .live_collection_removed_keys_mut()
            .get(&Key::from(name))
        {
            Some(Value::Array(removed)) => removed.values().cloned().collect(),
            _ => Vec::new(),
        };
        with_form_values(self, |form_values| {
            let data = property_accessor.get_value(form_values, PathArg::String(&property_path))?;
            let mut used_keys = if let Value::Array(data) = data {
                data.keys().map(Key::to_value).collect::<Vec<_>>()
            } else {
                property_accessor.set_value(
                    form_values,
                    PathArg::String(&property_path),
                    Value::Array(PhpArray::new()),
                )?;
                Vec::new()
            };

            used_keys.extend(removed_keys);
            let index = match max(used_keys) {
                Some(max) => add(&max, &Value::Int(1)).map_err(Error::Thrown)?,
                None => Value::Int(0),
            };
            let index = index
                .to_php_string()
                .map_or_default(|s| s.to_string_lossy().into_owned());
            property_accessor.set_value(
                form_values,
                PathArg::String(&format!("{property_path}[{index}]")),
                Value::Array(PhpArray::new()),
            )?;
            Ok(())
        })
    }

    /// `#[LiveAction] removeCollectionItem($propertyAccessor, $name,
    /// $index)`.
    ///
    /// # Errors
    ///
    /// What the property accessor throws.
    fn remove_collection_item(
        &mut self,
        property_accessor: &dyn PropertyAccessorInterface,
        name: &str,
        index: i64,
    ) -> Result<(), Error> {
        let property_path = field_name_to_property_path(name, self.form_name());
        with_form_values(self, |form_values| {
            let mut data =
                property_accessor.get_value(form_values, PathArg::String(&property_path))?;
            // unset($data[$index]) of an array; null stays null
            if let Value::Array(array) = &mut data {
                array.remove(&Key::Int(index));
            }
            property_accessor.set_value(form_values, PathArg::String(&property_path), data)?;
            Ok(())
        })?;

        // $this->liveCollectionRemovedKeys[$name][] = $index
        let removed_keys = self.live_collection_removed_keys_mut();
        let mut removed = match removed_keys.get(&Key::from(name)) {
            Some(Value::Array(removed)) => removed.clone(),
            _ => PhpArray::new(),
        };
        let _ = removed.push(Value::Int(index));
        removed_keys.insert(Key::from(name), Value::Array(removed));
        Ok(())
    }
}

/// `$this->formValues` as the value the accessor writes to.
fn with_form_values<T: LiveCollectionTrait + ?Sized>(
    component: &mut T,
    f: impl FnOnce(&mut Value) -> Result<(), Error>,
) -> Result<(), Error> {
    let form_values = component.form_values_mut();
    let mut value = Value::Array(mem::take(form_values));
    let result = f(&mut value);
    if let Value::Array(array) = value {
        *form_values = array;
    }
    result
}

/// `max($usedKeys)`: the first of the largest keys.
fn max(keys: Vec<Value>) -> Option<Value> {
    keys.into_iter().fold(None, |max, key| match max {
        Some(max) if compare(&key, &max) != Ordering::Greater => Some(max),
        _ => Some(key),
    })
}

/// `fieldNameToPropertyPath($collectionFieldName, $rootFormName)`: the
/// name without the root form's name, in brackets.
fn field_name_to_property_path(collection_field_name: &str, root_form_name: &str) -> String {
    let mut property_path = if collection_field_name.starts_with(root_form_name) {
        // substr_replace($name, '', 0, mb_strlen($root)): the root's
        // character count, in bytes
        let length = root_form_name
            .chars()
            .count()
            .min(collection_field_name.len());
        String::from_utf8_lossy(&collection_field_name.as_bytes()[length..]).into_owned()
    } else {
        collection_field_name.to_owned()
    };

    if !property_path.starts_with('[') {
        property_path = format!("[{property_path}]");
    }

    property_path
}
