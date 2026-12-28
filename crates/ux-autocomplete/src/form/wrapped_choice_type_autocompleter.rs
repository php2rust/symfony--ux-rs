//! Port of `Symfony\UX\Autocomplete\Form\WrappedChoiceTypeAutocompleter`:
//! the autocompleter of a choice form type, from the form's choices.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Form/WrappedChoiceTypeAutocompleter.php

use php_value::object::GenericObject;
use php_value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_form::choice_list::values::choice_list_of;
use symfony_form::choice_list::view::ChoiceGroupView;
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_form::form_view::FormViewRef;

use super::wrapped_autocompleter_trait::WrappedForm;
use crate::autocomplete_results::AutocompleteResults;
use crate::autocomplete_results_executor::page_out_of_range;
use crate::autocompleter_interface::AutocompleterInterface;
use crate::security::SecurityHelper;

/// `WrappedChoiceTypeAutocompleter::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\Form\\WrappedChoiceTypeAutocompleter";

/// `final class WrappedChoiceTypeAutocompleter implements
/// OptionsAwareAutocompleterInterface,
/// ExcludedValuesAwareAutocompleterInterface, ResetInterface`.
#[derive(Debug)]
pub struct WrappedChoiceTypeAutocompleter {
    wrapped: WrappedForm,
}

/// One choice: its text and value.
struct Choice {
    text: String,
    value: Value,
}

/// The key PHP makes of a value: `$array[$value]`.
fn array_key(value: &Value) -> Key {
    Key::from_bytes(value.to_php_string().unwrap_or_default().as_bytes())
}

/// The value and the label of each `ChoiceView` of a view's choices, those
/// of a `ChoiceGroupView` in its place.
fn choice_views(choices: &Value) -> Vec<(Key, Value)> {
    let Value::Array(choices) = choices else {
        return Vec::new();
    };
    choices
        .values()
        .filter_map(Value::as_object)
        .flat_map(|view| {
            if view.instance_of(ChoiceGroupView::CLASS) {
                return choice_views(&view.property(b"choices").unwrap_or_default());
            }
            vec![(
                array_key(&view.property(b"value").unwrap_or_default()),
                view.property(b"label").unwrap_or_default(),
            )]
        })
        .collect()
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

    /// `getChoicesFromForm($form, $view)`.
    fn get_choices_from_form(&self, view: &FormViewRef) -> Result<Vec<Choice>, Thrown> {
        let form = self.wrapped.get_form()?;
        let choice_list = form.get_config().get_attribute("choice_list", Value::Null);
        let Some(choice_list) = choice_list_of(&choice_list) else {
            return Ok(Vec::new());
        };

        // the views hold the labels computed with the "choice_label" option
        let mut labels = PhpArray::new();
        for name in ["choices", "preferred_choices"] {
            for (value, label) in choice_views(&view.var(name)) {
                if labels.get(&value).is_none_or(Value::is_null) {
                    labels.insert(value, label);
                }
            }
        }

        let original_keys = choice_list.get_original_keys().map_err(|e| e.to_thrown())?;
        let values = choice_list.get_values().map_err(|e| e.to_thrown())?;
        Ok(values
            .values()
            .map(|value| {
                let key = array_key(value);
                let label = labels
                    .get(&key)
                    .filter(|label| !label.is_null())
                    .or_else(|| original_keys.get(&key).filter(|label| !label.is_null()))
                    .unwrap_or(value);
                // `(string) false` is an empty string, too
                let text = label
                    .to_php_string_or_stringable()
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

    /// `orderPreferredChoicesFirst($form, $view, $choices)`.
    fn order_preferred_choices_first(
        &self,
        view: &FormViewRef,
        mut choices: Vec<Choice>,
    ) -> Result<Vec<Choice>, Thrown> {
        if !self
            .wrapped
            .get_form()?
            .get_config()
            .get_option("preferred_choices", Value::Null)
            .is_truthy()
        {
            return Ok(choices);
        }

        let mut ordered = Vec::with_capacity(choices.len());
        for (value, _) in choice_views(&view.var("preferred_choices")) {
            if let Some(position) = choices
                .iter()
                .position(|choice| array_key(&choice.value) == value)
            {
                ordered.push(choices.remove(position));
            }
        }
        ordered.append(&mut choices);
        Ok(ordered)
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
        let view = self
            .wrapped
            .get_form()?
            .create_view(None)
            .map_err(|e| e.to_thrown())?;

        let choices = self.get_choices_from_form(&view)?;
        let mut choices = self.order_preferred_choices_first(&view, choices)?;

        let excluded_values = self.wrapped.excluded_values();
        if !excluded_values.is_empty() {
            choices.retain(
                |choice| !matches!(&choice.value, Value::String(value) if excluded_values.contains(value)),
            );
        }

        // case-insensitive matching on the labels
        if !query.is_empty() {
            let query_lower = query.to_lowercase();
            choices.retain(|choice| choice.text.to_lowercase().contains(&query_lower));
        }

        let max_results = self.get_max_results()?.unwrap_or(10);
        let page = page.max(1);
        let offset = (page - 1)
            .checked_mul(max_results)
            .ok_or_else(page_out_of_range)?;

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

    fn is_excluded_values_aware(&self) -> bool {
        true
    }

    fn set_excluded_values(&self, values: Vec<PhpString>) {
        self.wrapped.set_excluded_values(values);
    }
}
