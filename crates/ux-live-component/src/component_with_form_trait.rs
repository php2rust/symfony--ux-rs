//! Port of `Symfony\UX\LiveComponent\ComponentWithFormTrait`: a live
//! component that renders a form and keeps its raw values in the
//! `formValues` live prop.
//!
//! The trait's properties are one [`FormState`] that the component holds;
//! [`ComponentWithFormTrait::form_state`] and
//! [`ComponentWithFormTrait::form_state_mut`] give it to the trait. Its
//! attributes (`#[LiveProp]` on `formName`, `formValues`, `isValidated`
//! and `validatedFields`, `#[ExposeInTemplate]` on `formView`,
//! `#[PostMount]` and `#[PreReRender]` hooks) are class metadata: a
//! component's class declares them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/ComponentWithFormTrait.php

use std::error::Error as StdError;
use std::fmt;

use php_value::{Key, PhpArray, Thrown, Value};
use symfony_form::choice_list::view::choice_group_view::ChoiceGroupView;
use symfony_form::exception::Error as FormError;
use symfony_form::form_interface::FormRef;
use symfony_form::form_view::{FormViewRef, view_of};
use symfony_http_kernel::exception::{HttpArgs, HttpException};

use crate::exception::{BAD_REQUEST_HTTP_EXCEPTION, UNPROCESSABLE_ENTITY_HTTP_EXCEPTION};
use crate::util::live_form_utility::{
    count_values, does_form_contain_any_errors, remove_paths_not_in_data,
};

/// PHP's default for the `max_input_vars` setting.
const MAX_INPUT_VARS: usize = 1000;

/// The most fields that a live request can ask to validate.
const MAX_VALIDATED_FIELDS: usize = 1000;

/// `TranslatableInterface::class`.
const TRANSLATABLE_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatableInterface";

/// What the trait's methods throw.
#[derive(Debug)]
pub enum Error {
    /// What the form throws.
    Form(FormError),
    /// The `UnprocessableEntityHttpException` of a form that is not valid, or
    /// the `BadRequestHttpException` of a request with too much data.
    Http(HttpException),
    /// A PHP error (a `form` value that is not a `FormView`).
    Thrown(Thrown),
}

impl From<FormError> for Error {
    fn from(error: FormError) -> Self {
        Self::Form(error)
    }
}

impl From<HttpException> for Error {
    fn from(error: HttpException) -> Self {
        Self::Http(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Form(error) => write!(f, "{error}"),
            Self::Http(error) => write!(f, "{error}"),
            Self::Thrown(error) => f.write_str(&error.message.to_string_lossy()),
        }
    }
}

impl StdError for Error {}

/// The exception as PHP code sees it: what a component's method throws.
impl From<Error> for Thrown {
    fn from(error: Error) -> Self {
        match error {
            Error::Form(error) => Self::new(error.class_name(), error.message, error.code),
            Error::Http(error) => Self::new(
                if error.get_status_code() == 400 {
                    BAD_REQUEST_HTTP_EXCEPTION
                } else {
                    UNPROCESSABLE_ENTITY_HTTP_EXCEPTION
                },
                error.get_message().clone(),
                error.get_code(),
            ),
            Error::Thrown(thrown) => thrown,
        }
    }
}

/// The properties of the trait.
#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the trait's properties: isValidated and shouldAutoSubmitForm"
)]
pub struct FormState {
    /// `private ?FormView $formView`.
    pub form_view: Option<FormViewRef>,
    /// `private ?FormInterface $form`.
    pub form: Option<FormRef>,
    /// `#[LiveProp] public ?string $formName`: the name prefix the form
    /// uses.
    pub form_name: Option<String>,
    /// `#[LiveProp(writable: true, fieldName: 'getFormName()')] public
    /// array $formValues`: the raw form values.
    pub form_values: PhpArray,
    /// `#[LiveProp(writable: true)] public bool $isValidated`: whether the
    /// entire component has been validated.
    pub is_validated: bool,
    /// `#[LiveProp(writable: true)] public array $validatedFields`: the
    /// fields that have been validated.
    pub validated_fields: PhpArray,
    /// `private bool $shouldAutoSubmitForm`.
    pub should_auto_submit_form: bool,
}

impl Default for FormState {
    fn default() -> Self {
        Self {
            form_view: None,
            form: None,
            form_name: None,
            form_values: PhpArray::new(),
            is_validated: false,
            validated_fields: PhpArray::new(),
            should_auto_submit_form: true,
        }
    }
}

/// `trait ComponentWithFormTrait`.
pub trait ComponentWithFormTrait {
    /// The trait's properties.
    fn form_state(&self) -> &FormState;

    /// The trait's properties, to change.
    fn form_state_mut(&mut self) -> &mut FormState;

    /// `instantiateForm()`: the full, top-level form of the component.
    ///
    /// # Errors
    ///
    /// What making the form throws.
    fn instantiate_form(&mut self) -> Result<FormRef, Error>;

    /// `getDataModelValue()`: the `data-model` value of the `<form>` tag,
    /// `None` for no attribute. By default the component re-renders each
    /// time a field changes.
    fn get_data_model_value(&self) -> Option<String> {
        Some("on(change)|*".to_owned())
    }

    /// `#[PostMount] initializeForm($data)`: takes a `form` view from the
    /// data and sets the form values from the form view.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a `form` that is not a `FormView`, or what making
    /// the form or its view throws.
    fn initialize_form(&mut self, mut data: PhpArray) -> Result<PhpArray, Error> {
        // allow the FormView object to be passed into the component() as "form"
        let key = Key::from("form");
        if let Some(form) = data.get(&key).cloned() {
            self.form_state_mut().form_view = match &form {
                Value::Null => None,
                value => Some(view_of(value).ok_or_else(|| {
                    Error::Thrown(Thrown::new(
                        "TypeError",
                        format!(
                            "Cannot assign {} to property $formView of type ?Symfony\\Component\\Form\\FormView",
                            value.debug_type()
                        ),
                        0,
                    ))
                })?),
            };
            self.use_name_attributes_as_model_name()?;

            data.remove(&key);

            // if a FormView is passed in and it contains any errors, then
            // we mark that this entire component has been validated so that
            // all validation errors continue showing on re-render
            if self
                .form_state()
                .form_view
                .as_ref()
                .is_some_and(does_form_contain_any_errors)
            {
                let state = self.form_state_mut();
                state.is_validated = true;
                state.validated_fields = PhpArray::new();
            }
        }

        // set the formValues from the initial form view's data
        let form_view = self.get_form_view()?;
        self.form_state_mut().form_values = extract_form_values(&form_view);

        Ok(data)
    }

    /// `#[PreReRender] submitFormOnRender()`: submits the form unless it
    /// was submitted or reset already.
    ///
    /// # Errors
    ///
    /// What [`ComponentWithFormTrait::submit_form`] throws.
    fn submit_form_on_render(&mut self) -> Result<(), Error> {
        if self.form_state().should_auto_submit_form {
            let validate_all = self.form_state().is_validated;
            self.submit_form(validate_all)?;
        }
        Ok(())
    }

    /// `getFormView()`.
    ///
    /// # Errors
    ///
    /// What making the form or its view throws.
    fn get_form_view(&mut self) -> Result<FormViewRef, Error> {
        if let Some(form_view) = &self.form_state().form_view {
            return Ok(form_view.clone());
        }
        let form_view = self.get_form()?.create_view(None)?;
        self.form_state_mut().form_view = Some(form_view.clone());
        self.use_name_attributes_as_model_name()?;
        Ok(form_view)
    }

    /// `getFormName()`: the `name` var of the form view.
    ///
    /// # Errors
    ///
    /// What making the form or its view throws.
    fn get_form_name(&mut self) -> Result<String, Error> {
        if let Some(form_name) = &self.form_state().form_name {
            return Ok(form_name.clone());
        }
        let name = self.get_form_view()?.var("name");
        let form_name = name
            .to_php_string()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        self.form_state_mut().form_name = Some(form_name.clone());
        Ok(form_name)
    }

    /// `resetForm($soft)`: the form in its initial state; a soft reset
    /// keeps the form values.
    ///
    /// # Errors
    ///
    /// What making the form or its view throws.
    fn reset_form(&mut self, soft: bool) -> Result<(), Error> {
        // prevent the system from trying to submit this reset form
        let state = self.form_state_mut();
        state.should_auto_submit_form = false;
        state.form = None;
        state.form_view = None;
        if !soft {
            let form_view = self.get_form_view()?;
            self.form_state_mut().form_values = extract_form_values(&form_view);
        }
        Ok(())
    }

    /// `submitForm($validateAll)`: submits the form values.
    ///
    /// # Errors
    ///
    /// An `UnprocessableEntityHttpException` with the errors of a form
    /// that is not valid, a `BadRequestHttpException` for too many values or
    /// for validated fields that are too many or not strings, or what the
    /// form throws.
    fn submit_form(&mut self, validate_all: bool) -> Result<(), Error> {
        if self.form_state().form_view.is_some() {
            // Two scenarios can cause this:
            // 1) Not intended: form was already submitted and validated in the same main request.
            // 2) Expected: form was submitted during a sub-request (e.g., a batch action).
            //
            // Before 2.23, both cases triggered an exception.
            // Since 2.23, we reset the form (preserving its values) to handle case 2 correctly.
            self.reset_form(true)?;
        }

        check_limits(self.form_state())?;

        let form = self.get_form()?;
        form.submit(Value::Array(self.form_state().form_values.clone()), true)?;
        self.form_state_mut().should_auto_submit_form = false;

        if validate_all {
            // mark the entire component as validated
            let state = self.form_state_mut();
            state.is_validated = true;
            // set fields back to empty, as now the *entire* object is validated.
            state.validated_fields = PhpArray::new();
        } else {
            // we only want to validate fields in validatedFields
            // but really, everything is validated at this point, which
            // means we need to clear validation on non-matching fields
            clear_errors_for_non_validated_fields(
                &self.form_state().validated_fields,
                &form,
                &form.get_name(),
            );
        }

        // re-extract the "view" values in case the submitted data
        // changed the underlying data or structure of the form
        let form_view = self.get_form_view()?;
        let form_values = extract_form_values(&form_view);

        // remove any validatedFields that do not exist in data anymore
        let paths = self
            .form_state()
            .validated_fields
            .iter()
            .map(|(_, path)| {
                path.to_php_string()
                    .map_or_default(|path| path.to_string_lossy().into_owned())
            })
            .collect::<Vec<_>>();
        let mut data = PhpArray::new();
        data.insert(form.get_name().as_str(), Value::Array(form_values.clone()));
        let state = self.form_state_mut();
        state.form_values = form_values;
        state.validated_fields = PhpArray::list(
            remove_paths_not_in_data(&paths, &data)
                .into_iter()
                .map(Value::from),
        );

        if !form.is_valid()? {
            let errors = extract_errors(&form, &form.get_name())?;
            return Err(
                HttpException::unprocessable_entity(HttpArgs::message(format!(
                    "Form validation failed:\n{}",
                    errors.join("\n")
                )))
                .into(),
            );
        }
        Ok(())
    }

    /// `getForm()`: the form, made once by
    /// [`ComponentWithFormTrait::instantiate_form`].
    ///
    /// # Errors
    ///
    /// What making the form throws.
    fn get_form(&mut self) -> Result<FormRef, Error> {
        if let Some(form) = &self.form_state().form {
            return Ok(form.clone());
        }
        let form = self.instantiate_form()?;
        self.form_state_mut().form = Some(form.clone());
        Ok(form)
    }

    /// `useNameAttributesAsModelName()`: puts the
    /// [`ComponentWithFormTrait::get_data_model_value`] in the
    /// `data-model` attribute of the form, so that each field is a model
    /// by its `name` attribute.
    ///
    /// # Errors
    ///
    /// What making the form or its view throws.
    fn use_name_attributes_as_model_name(&mut self) -> Result<(), Error> {
        let model_value = self.get_data_model_value();
        let form_view = self.get_form_view()?;
        let mut attributes = match form_view.var("attr") {
            Value::Array(attributes) => attributes,
            _ => PhpArray::new(),
        };
        let key = Key::from("data-model");
        match model_value {
            None => {
                attributes.remove(&key);
            }
            Some(model_value) => attributes.insert(key, Value::from(model_value)),
        }
        form_view.set_var("attr", Value::Array(attributes));
        Ok(())
    }
}

/// The limits of `submitForm()` for what a live request sends.
fn check_limits(state: &FormState) -> Result<(), HttpException> {
    let bad_request = |message: &str| Err(HttpException::bad_request(HttpArgs::message(message)));

    // a live request sends its values as JSON, which "max_input_vars" doesn't limit
    // like the fields of a regular form
    if count_values(&state.form_values) > MAX_INPUT_VARS {
        return bad_request(
            "The form was sent more values than the \"max_input_vars\" PHP setting allows.",
        );
    }

    if state.validated_fields.len() > MAX_VALIDATED_FIELDS {
        return bad_request("Too many validated fields.");
    }

    if !state
        .validated_fields
        .values()
        .all(|field| matches!(field, Value::String(_)))
    {
        return bad_request("The validated fields must be strings.");
    }

    Ok(())
}

/// `isFieldDisabled($view)`: a field can be disabled at the form level (the
/// `disabled` option) or only in HTML (a `disabled` attribute, e.g. set
/// through `choice_attr`): browsers do not submit the control in either
/// case.
fn is_field_disabled(view: &FormViewRef) -> bool {
    view.var("disabled").is_truthy()
        || matches!(view.var("attr"), Value::Array(attributes)
            if attributes.get(&Key::from("disabled")).is_some_and(Value::is_truthy))
}

/// The submitted value of an expanded `ChoiceType`. The `value` already
/// aggregates the checked checkboxes/radios, but browsers never submit
/// disabled controls, so the values of disabled choices are dropped.
fn expanded_value(view: &FormViewRef, value: Value, multiple: bool) -> Value {
    let disabled_values: Vec<Value> = view
        .children()
        .iter()
        .filter(|(_, child)| is_field_disabled(child))
        .map(|(_, child)| child.var("value"))
        .collect();
    // array_diff(): compared as strings
    let is_disabled = |value: &Value| {
        disabled_values
            .iter()
            .any(|disabled| disabled.to_php_string() == value.to_php_string())
    };
    let values = match value {
        Value::Null => PhpArray::new(),
        Value::Array(values) => values,
        value => PhpArray::list([value]),
    };
    let mut submitted = values
        .values()
        .filter(|value| !is_disabled(value))
        .cloned()
        .collect::<Vec<_>>()
        .into_iter();

    if multiple {
        Value::Array(PhpArray::list(submitted))
    } else {
        submitted.next().unwrap_or_else(|| Value::from(""))
    }
}

/// `extractFormValues($formView)`: the values of the form, as the raw POST
/// data of the form when it is submitted without changes.
#[must_use]
pub fn extract_form_values(form_view: &FormViewRef) -> PhpArray {
    let mut values = PhpArray::new();

    for (_, child) in form_view.children() {
        let vars = child.vars();
        let var = |name: &str| vars.get(&Key::from(name)).cloned().unwrap_or(Value::Null);
        let has = |name: &str| vars.contains_key(&Key::from(name));
        let name = key_of(&var("name"));

        // if there are children, expand their values recursively
        // UNLESS the field is "expanded": in that case the value
        // is already correct. For example, an expanded ChoiceType with
        // options "text" and "phone" would already have a value in the format
        // ["text"] (assuming "text" is checked and "phone" is not).
        // "compound" is how we know if a field holds children. The extra
        // "compound_data" is a special flag to workaround the fact that
        // the "autocomplete" library fakes their compound fake incorrectly.
        let is_compound = match var("compound_data") {
            Value::Null => var("compound"),
            compound_data => compound_data,
        };
        if is_compound.is_truthy() && !var("expanded").is_truthy() {
            values.insert(name, Value::Array(extract_form_values(&child)));
            continue;
        }

        // <input type="checkbox">
        if has("checked") {
            let value = if var("checked").is_truthy() && !is_field_disabled(&child) {
                var("value")
            } else {
                Value::Null
            };
            values.insert(name, value);
            continue;
        }

        // Expanded ChoiceType - Simulate browser behavior
        if var("expanded").is_truthy() {
            values.insert(
                name,
                expanded_value(&child, var("value"), var("multiple").is_truthy()),
            );
            continue;
        }

        // <select> - Simulate browser behavior
        // When no option is selected, browsers send the value of the first
        // option, when the following conditions are met:
        let placeholder = var("placeholder");
        if has("choices")
            && var("choices").is_truthy() // has defined choices
            && var("required").is_truthy() // is required
            && !var("disabled").is_truthy() // is not disabled
            && matches!(var("value"), Value::String(value) if value.is_empty()) // has no value set  ("0" can be a value)
            // @see \Symfony\Component\Form\Extension\Core\Type\ChoiceType::buildView()
            && ["choices", "expanded", "multiple", "placeholder", "placeholder_in_choices", "preferred_choices"]
                .iter()
                .all(|name| has(name))
            && !var("expanded").is_truthy() // is a <select>     (not a radio/checkbox)
            && !var("multiple").is_truthy() // is not multiple
            && !matches!(placeholder, Value::String(_)) // has no placeholder (empty string is valid)
            && !matches!(&placeholder, Value::Object(object) if object.instance_of(TRANSLATABLE_INTERFACE))
        // has no placeholder (translatable interface is valid)
        {
            // preferred_choices has precedence, as they rendered before regular choices
            let preferred_choices = var("preferred_choices");
            let choices = if preferred_choices.is_truthy() {
                preferred_choices
            } else {
                var("choices")
            };
            values.insert(name, first_choice_value(choices));
            continue;
        }

        values.insert(name, var("value"));
    }

    values
}

/// The `value` of the first choice view, in the first group of the
/// choices that are groups.
fn first_choice_value(mut choices: Value) -> Value {
    let choice = loop {
        // $choices[array_key_first($choices)]
        let choice = match &choices {
            Value::Array(array) => array
                .first()
                .map_or(Value::Null, |(_, choice)| choice.clone()),
            _ => Value::Null,
        };
        let Value::Object(group) = &choice else {
            break choice;
        };
        if !group.instance_of(ChoiceGroupView::CLASS) {
            break choice;
        }
        choices = group.property(b"choices").unwrap_or(Value::Null);
        if !choices.is_truthy() {
            break choice;
        }
    };

    // $choice?->value
    match choice {
        Value::Object(choice) => choice.property(b"value").unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// `clearErrorsForNonValidatedFields($form, $currentPath)`: clears the
/// errors of the form and its children whose path is not in
/// `validated_fields`.
pub fn clear_errors_for_non_validated_fields(
    validated_fields: &PhpArray,
    form: &FormRef,
    current_path: &str,
) {
    // !$currentPath || !\in_array($currentPath, $this->validatedFields, true)
    let validated = validated_fields
        .iter()
        .any(|(_, field)| matches!(field, Value::String(field) if field.as_bytes() == current_path.as_bytes()));
    if current_path.is_empty() || current_path == "0" || !validated {
        // a form that is not a ClearableErrorsInterface clears nothing
        form.clear_errors(false);
    }

    for (name, child) in form.all() {
        clear_errors_for_non_validated_fields(
            validated_fields,
            &child,
            &format!("{current_path}.{name}"),
        );
    }
}

/// `extractErrors($form, $prefix)`: `path: message` for each error of the
/// form and its children.
///
/// # Errors
///
/// What `getErrors()` throws.
pub fn extract_errors(form: &FormRef, prefix: &str) -> Result<Vec<String>, Error> {
    let mut errors = Vec::new();

    for error in &form.get_errors(false, false)? {
        if let Some(error) = error.error() {
            errors.push(format!("{prefix}: {}", error.get_message()));
        }
    }

    for (name, child) in form.all() {
        errors.extend(extract_errors(&child, &format!("{prefix}.{name}"))?);
    }

    Ok(errors)
}

/// The array key of a value (`$values[$name]`).
fn key_of(value: &Value) -> Key {
    match value {
        Value::Int(int) => Key::from(*int),
        value => Key::from_bytes(
            value
                .to_php_string()
                .map_or_default(|name| name.as_bytes().to_vec())
                .as_slice(),
        ),
    }
}
