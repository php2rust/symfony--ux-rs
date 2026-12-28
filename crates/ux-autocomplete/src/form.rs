//! The form types, the type extension and the autocompleters that wrap
//! a form type.
//!
//! Upstream: none

pub mod as_autocomplete_field;
pub mod autocomplete_choice_type;
pub mod autocomplete_choice_type_extension;
pub mod autocomplete_type_trait;
pub mod base_entity_autocomplete_type;
pub mod field_value_choice_loader;
pub mod wrapped_autocompleter_trait;
pub mod wrapped_choice_type_autocompleter;
pub mod wrapped_entity_type_autocompleter;

use php_value::{Key, PhpArray, Thrown, Value};
use symfony_form::exception::Error;
use symfony_options_resolver::exception::Error as OptionsError;

/// `$options[$name]`, `null` when missing.
pub(crate) fn option(options: &PhpArray, name: &str) -> Value {
    options
        .get(&Key::from(name))
        .cloned()
        .unwrap_or(Value::Null)
}

/// An options-resolver exception, as the form throws it.
pub(crate) fn options_error(error: &OptionsError) -> Error {
    Error::php(Thrown::new(
        error.class().name(),
        error.message().to_string_lossy().into_owned(),
        0,
    ))
}
