//! Port of `Symfony\UX\Autocomplete\Form\AutocompleteTypeTrait`: the
//! autocomplete URL of `BaseEntityAutocompleteType` and
//! `AutocompleteChoiceType`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Form/AutocompleteTypeTrait.php

use php_value::{Key, PhpArray, Thrown, Value};
use symfony_form::exception::Error;
use symfony_form::form_builder_interface::FormBuilderInterface;

use super::as_autocomplete_field::{AsAutocompleteField, Kind};
use crate::url_generator::UrlGenerator;

/// `resolveAutocompleteUrl($builder, $options, $attributeClass)`: the
/// `autocomplete_url` option, else the URL of the route of the form
/// type's attribute.
///
/// # Errors
///
/// A `LogicException` when there is no URL and no attribute, and what
/// the router throws.
pub fn resolve_autocomplete_url(
    url_generator: &UrlGenerator,
    builder: &dyn FormBuilderInterface,
    options: &PhpArray,
    kind: Kind,
) -> Result<Value, Error> {
    let url = options
        .get(&Key::from("autocomplete_url"))
        .cloned()
        .unwrap_or(Value::Null);
    if url.is_truthy() {
        return Ok(url);
    }

    let form_type = builder.get_type()?.get_inner_type();
    let form_type_class = form_type.class();
    let Some(attribute) = AsAutocompleteField::get_instance(kind, form_type_class) else {
        return Err(Error::php(Thrown::new(
            "LogicException",
            format!(
                "You must either provide your own autocomplete_url, or add #[{}] attribute to \"{form_type_class}\".",
                kind.class()
            ),
            0,
        )));
    };

    // `$attribute->getAlias() ?: shortName(...)`.
    let alias = match attribute.get_alias() {
        Some(alias) if !alias.is_empty() && alias != "0" => alias.to_owned(),
        _ => AsAutocompleteField::short_name(form_type_class),
    };
    let mut parameters = PhpArray::new();
    parameters.insert(Key::from("alias"), Value::from(alias.as_str()));
    url_generator
        .generate(attribute.get_route(), parameters)
        .map(|url| Value::from(url.as_str()))
        .map_err(Error::php)
}
