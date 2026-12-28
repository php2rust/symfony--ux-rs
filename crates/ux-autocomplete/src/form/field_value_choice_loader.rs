//! Port of
//! `Symfony\UX\Autocomplete\Form\ChoiceList\Loader\FieldValueChoiceLoader`:
//! the choices of the given values, loaded with a query on the field the
//! values are read from.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Form/ChoiceList/Loader/FieldValueChoiceLoader.php

use std::any::Any;
use std::slice;

use php_value::{Key, PhpArray, Value};
use symfony_doctrine_bridge::form::choice_list::entity_loader_interface::EntityLoaderRef;
use symfony_form::callable::Callable;
use symfony_form::choice_list::choice_list_interface::ChoiceListRef;
use symfony_form::choice_list::loader::choice_loader_interface::{
    ChoiceLoaderInterface, ChoiceLoaderRef,
};
use symfony_form::exception::Error;

/// `FieldValueChoiceLoader::class`.
pub const CLASS: &str =
    "Symfony\\UX\\Autocomplete\\Form\\ChoiceList\\Loader\\FieldValueChoiceLoader";

/// `final class FieldValueChoiceLoader implements ChoiceLoaderInterface`.
pub struct FieldValueChoiceLoader {
    decorated: ChoiceLoaderRef,
    entity_loader: EntityLoaderRef,
    field: String,
}

impl FieldValueChoiceLoader {
    /// `new FieldValueChoiceLoader($decorated, $entityLoader, $field)`.
    #[must_use]
    pub fn new(decorated: ChoiceLoaderRef, entity_loader: EntityLoaderRef, field: &str) -> Self {
        Self {
            decorated,
            entity_loader,
            field: field.to_owned(),
        }
    }
}

/// The key PHP makes of a string: `$array[(string) $value]`.
fn array_key(value: &Value) -> Key {
    Key::from_bytes(
        value
            .to_php_string_or_stringable()
            .unwrap_or_default()
            .as_bytes(),
    )
}

impl ChoiceLoaderInterface for FieldValueChoiceLoader {
    fn load_choice_list(&self, value: Option<&Callable>) -> Result<ChoiceListRef, Error> {
        self.decorated.load_choice_list(value)
    }

    fn load_choices_for_values(
        &self,
        values: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        let Some(value) = value.filter(|_| !values.is_empty()) else {
            return self.decorated.load_choices_for_values(values, value);
        };

        let mut objects_by_value = PhpArray::new();
        for object in self
            .entity_loader
            .get_entities_by_ids(&self.field, values)?
            .values()
        {
            let object_value = value.call(slice::from_ref(object))?;
            objects_by_value.insert(array_key(&object_value), object.clone());
        }

        let mut choices = PhpArray::new();
        for (i, given_value) in values.iter() {
            if let Some(object) = objects_by_value.get(&array_key(given_value)) {
                choices.insert(i.clone(), object.clone());
            }
        }

        Ok(choices)
    }

    fn load_values_for_choices(
        &self,
        choices: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        self.decorated.load_values_for_choices(choices, value)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
