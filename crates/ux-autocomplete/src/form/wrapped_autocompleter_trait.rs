//! Port of `Symfony\UX\Autocomplete\Form\WrappedAutocompleterTrait`: the
//! form that the wrapped autocompleters read their options from.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Form/WrappedAutocompleterTrait.php

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use php_value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_form::callable::Callable;
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_form::form_interface::FormRef;

use crate::security::SecurityHelper;

/// The trait's state: the form type, the factory, the options, the
/// excluded values and the form once it is made.
pub struct WrappedForm {
    form_type: String,
    form_factory: FormFactoryRef,
    form: Mutex<Option<FormRef>>,
    options: Mutex<PhpArray>,
    excluded_values: Mutex<Vec<PhpString>>,
}

impl fmt::Debug for WrappedForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WrappedForm")
            .field("form_type", &self.form_type)
            .finish_non_exhaustive()
    }
}

/// A lock that a panic while it was held does not poison.
#[expect(
    clippy::disallowed_methods,
    reason = "the guarded values stay valid after a panic"
)]
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl WrappedForm {
    /// The state of an autocompleter for `form_type`.
    #[must_use]
    pub fn new(form_type: &str, form_factory: FormFactoryRef) -> Self {
        Self {
            form_type: form_type.to_owned(),
            form_factory,
            form: Mutex::new(None),
            options: Mutex::new(PhpArray::new()),
            excluded_values: Mutex::new(Vec::new()),
        }
    }

    /// `setOptions($options)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` once the form is made.
    pub fn set_options(&self, mut options: PhpArray) -> Result<(), Thrown> {
        if lock(&self.form).is_some() {
            return Err(Thrown::new(
                "LogicException",
                "The options can only be set before the form is created.",
                0,
            ));
        }
        // the extra options of a request always contain their checksum: an
        // empty array means that the request has none
        let extra_options = Key::from("extra_options");
        if matches!(options.get(&extra_options), Some(Value::Array(extra)) if extra.is_empty()) {
            options.remove(&extra_options);
        }
        *lock(&self.options) = options;
        Ok(())
    }

    /// `setExcludedValues($values)`.
    pub fn set_excluded_values(&self, values: Vec<PhpString>) {
        *lock(&self.excluded_values) = values;
    }

    /// `$this->excludedValues`.
    #[must_use]
    pub fn excluded_values(&self) -> Vec<PhpString> {
        lock(&self.excluded_values).clone()
    }

    /// `$this->formType`.
    #[must_use]
    pub fn form_type(&self) -> &str {
        &self.form_type
    }

    /// `reset()`: the next call makes the form again, without excluded
    /// values.
    pub fn reset(&self) {
        *lock(&self.form) = None;
        lock(&self.excluded_values).clear();
    }

    /// `isGranted($security)`: the form's `security` option, with the
    /// autocompleter `subject` as the subject of a role.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for any other option value, and
    /// what the form, the security checks or the callable throw.
    pub fn is_granted(&self, security: &SecurityHelper, subject: &Value) -> Result<bool, Thrown> {
        let security_option = self
            .get_form()?
            .get_config()
            .get_option("security", Value::Null);

        if matches!(security_option, Value::Bool(false)) {
            return Ok(true);
        }
        if let Value::String(_) = security_option {
            return security.is_granted(&security_option, subject);
        }
        if let Some(callable) = Callable::from_value(&security_option) {
            return callable
                .call(&[security.value().clone()])
                .map(|granted| granted.is_truthy())
                .map_err(|e| e.to_thrown());
        }

        Err(Thrown::new(
            "InvalidArgumentException",
            "Invalid passed to the \"security\" option: it must be the boolean false, a string role or a callable.",
            0,
        ))
    }

    /// `getForm()`: the form, made on first use with the options.
    ///
    /// # Errors
    ///
    /// What the form factory throws.
    pub fn get_form(&self) -> Result<FormRef, Thrown> {
        if let Some(form) = lock(&self.form).as_ref() {
            return Ok(form.clone());
        }
        let options = lock(&self.options).clone();
        let created = self
            .form_factory
            .create(&self.form_type, Value::Null, options)
            .map_err(|e| e.to_thrown())?;
        *lock(&self.form) = Some(created.clone());
        Ok(created)
    }
}
