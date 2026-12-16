//! Port of `Symfony\UX\Autocomplete\Form\WrappedChoiceTypeAutocompleter`:
//! the autocompleter of a choice form type, from the form's choices.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Form/WrappedChoiceTypeAutocompleter.php

use php_value::object::GenericObject;
use php_value::{Key, PhpArray, Thrown, Value};
use symfony_form::choice_list::values::choice_list_of;
use symfony_form::form_factory_interface::FormFactoryRef;

use super::wrapped_autocompleter_trait::WrappedForm;
use crate::autocomplete_results::AutocompleteResults;
use crate::autocompleter_interface::AutocompleterInterface;
use crate::security::SecurityHelper;

/// `WrappedChoiceTypeAutocompleter::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\Form\\WrappedChoiceTypeAutocompleter";

/// `final class WrappedChoiceTypeAutocompleter implements
/// OptionsAwareAutocompleterInterface, ResetInterface`.
#[derive(Debug)]
pub struct WrappedChoiceTypeAutocompleter {
    wrapped: WrappedForm,
}

/// One choice: its text and value.
struct Choice {
    text: String,
    value: Value,
}

impl WrappedChoiceTypeAutocompleter {
    /// `new WrappedChoiceTypeAutocompleter($formType, $formFactory)`.
    #[must_use]
    pub fn new(form_type: &str, form_factory: FormFactoryRef) -> Self {
        Self {
            wrapped: WrappedForm::new(form_type, form_factory),
        }
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.wrapped.reset();
    }

    /// `getChoicesFromForm($form)`.
    fn get_choices_from_form(&self) -> Result<Vec<Choice>, Thrown> {
        let form = self.wrapped.get_form()?;
        let choice_list = form.get_config().get_attribute("choice_list", Value::Null);
        let Some(choice_list) = choice_list_of(&choice_list) else {
            return Ok(Vec::new());
        };

        let original_keys = choice_list.get_original_keys().map_err(|e| e.to_thrown())?;
        let values = choice_list.get_values().map_err(|e| e.to_thrown())?;
        Ok(values
            .values()
            .map(|value| {
                let key = Key::from_bytes(value.to_php_string().unwrap_or_default().as_bytes());
                let text = original_keys
                    .get(&key)
                    .filter(|text| !text.is_null())
                    .unwrap_or(value)
                    .to_php_string()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                Choice {
                    text,
                    value: value.clone(),
                }
            })
            .collect())
    }

    /// `getMaxResults()`.
    fn get_max_results(&self) -> Result<Option<i64>, Thrown> {
        let max_results = self
            .wrapped
            .get_form()?
            .get_config()
            .get_option("max_results", Value::Null);
        Ok(match max_results {
            Value::Int(max_results) => Some(max_results),
            _ => None,
        })
    }
}

impl AutocompleterInterface for WrappedChoiceTypeAutocompleter {
    fn fetch_results(&self, query: &str, page: i64) -> Result<AutocompleteResults, Thrown> {
        let mut choices = self.get_choices_from_form()?;

        // case-insensitive matching on the labels
        if !query.is_empty() {
            let query_lower = query.to_lowercase();
            choices.retain(|choice| choice.text.to_lowercase().contains(&query_lower));
        }

        let max_results = self.get_max_results()?.unwrap_or(10);
        let page = page.max(1);
        let offset = (page - 1).saturating_mul(max_results);

        let count = i64::try_from(choices.len()).unwrap_or(i64::MAX);
        let has_next_page = count > offset.saturating_add(max_results);
        let start = usize::try_from(offset).unwrap_or(usize::MAX);
        let length = usize::try_from(max_results).unwrap_or(0);
        let paged_choices = choices
            .into_iter()
            .skip(start)
            .take(length)
            .map(|choice| {
                let mut row = PhpArray::new();
                row.insert(Key::from("value"), choice.value);
                row.insert(Key::from("text"), Value::from(choice.text.as_str()));
                row
            })
            .collect();

        Ok(AutocompleteResults::new(
            paged_choices,
            has_next_page,
            Vec::new(),
        ))
    }

    fn is_granted(&self, security: &SecurityHelper) -> Result<bool, Thrown> {
        // `$this` as the subject: a stand-in object of this class.
        let subject = Value::new_object(GenericObject::new(CLASS, PhpArray::new()));
        self.wrapped.is_granted(security, &subject)
    }

    fn is_options_aware(&self) -> bool {
        true
    }

    fn set_options(&self, options: PhpArray) -> Option<Result<(), Thrown>> {
        Some(self.wrapped.set_options(options))
    }
}
