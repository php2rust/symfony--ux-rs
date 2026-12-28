//! Port of `Symfony\UX\Autocomplete\Form\AutocompleteChoiceTypeExtension`:
//! the `autocomplete` options of `ChoiceType` and `TextType`, and the
//! Stimulus controller attributes of their views.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Form/AutocompleteChoiceTypeExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "the translator is a shared service (Arc)"
)]

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php_value::base64::encode as base64_encode;
use php_value::json::{JSON_PRESERVE_ZERO_FRACTION, encode as json_encode};
use php_value::url::{http_build_query, parse_url, rawurldecode};
use php_value::{Key, PhpArray, Thrown, Value};
use symfony_form::exception::Error;
use symfony_form::extension::core::types::{choice_type, text_type};
use symfony_form::form_interface::FormRef;
use symfony_form::form_type_extension_interface::FormTypeExtensionInterface;
use symfony_form::form_view::FormViewRef;
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};
use symfony_translation_contracts::TranslatorInterface;

use super::{option, options_error};
use crate::checksum::checksum_calculator::ChecksumCalculator;

/// `AutocompleteChoiceTypeExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\Form\\AutocompleteChoiceTypeExtension";

/// `AutocompleteChoiceTypeExtension::CHECKSUM_KEY`.
pub const CHECKSUM_KEY: &str = "@checksum";

/// The Stimulus controller of the field.
const CONTROLLER_NAME: &str = "symfony--ux-autocomplete--autocomplete";

/// `final class AutocompleteChoiceTypeExtension extends
/// AbstractTypeExtension`.
#[derive(Clone)]
pub struct AutocompleteChoiceTypeExtension {
    checksum_calculator: ChecksumCalculator,
    translator: Option<Arc<dyn TranslatorInterface>>,
}

impl fmt::Debug for AutocompleteChoiceTypeExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AutocompleteChoiceTypeExtension")
            .field("translator", &self.translator.is_some())
            .finish_non_exhaustive()
    }
}

impl AutocompleteChoiceTypeExtension {
    /// `new AutocompleteChoiceTypeExtension($checksumCalculator,
    /// $translator)`.
    #[must_use]
    pub fn new(
        checksum_calculator: ChecksumCalculator,
        translator: Option<Arc<dyn TranslatorInterface>>,
    ) -> Self {
        Self {
            checksum_calculator,
            translator,
        }
    }

    /// `getUrlWithExtraOptions($url, $extraOptions)`.
    fn get_url_with_extra_options(
        &self,
        url: &str,
        extra_options: &PhpArray,
    ) -> Result<String, Thrown> {
        validate_extra_options(extra_options)?;

        let mut extra_options = extra_options.clone();
        let checksum = self
            .checksum_calculator
            .calculate_for_array(&extra_options, &get_url_path(url))?;
        extra_options.insert(Key::from(CHECKSUM_KEY), Value::from(checksum.as_str()));
        let json = json_encode(
            &Value::Array(extra_options),
            JSON_PRESERVE_ZERO_FRACTION,
            512,
        )
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default();
        let mut query = PhpArray::new();
        query.insert(
            Key::from("extra_options"),
            Value::from(base64_encode(json.as_bytes()).as_str()),
        );
        let query = http_build_query(&query, b"&").unwrap_or_default();

        Ok(format!(
            "{url}{}{}",
            if has_url_parameters(url) { '&' } else { '?' },
            String::from_utf8_lossy(&query)
        ))
    }

    /// `trans($message)`: the message in the `AutocompleteBundle` domain.
    fn trans(&self, message: &Value) -> Result<Value, Thrown> {
        let message = message.to_php_string().unwrap_or_default();
        let Some(translator) = &self.translator else {
            return Ok(Value::String(message));
        };
        translator
            .trans(
                Some(message.as_bytes()),
                &PhpArray::new(),
                Some("AutocompleteBundle"),
                None,
            )
            .map(Value::String)
    }
}

/// `getUrlPath($url)`: the decoded path of the URL, which the controller
/// compares with the path of the request.
fn get_url_path(url: &str) -> Vec<u8> {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    rawurldecode(without_authority(path).unwrap_or(path).as_bytes())
}

/// What follows `{^(?:[a-z][a-z0-9+.\-]*:)?//[^/]*}i` in `url`.
fn without_authority(url: &str) -> Option<&str> {
    let after_scheme = match url.split_once(':') {
        Some((scheme, rest))
            if scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'.' | b'-')) =>
        {
            rest
        }
        _ => url,
    };
    let after_slashes = after_scheme.strip_prefix("//")?;
    Some(&after_slashes[after_slashes.find('/').unwrap_or(after_slashes.len())..])
}

/// `hasUrlParameters($url)`: the URL has a query.
fn has_url_parameters(url: &str) -> bool {
    parse_url(url.as_bytes()).is_some_and(|parsed| parsed.query.is_some())
}

/// `validateExtraOptions($extraOptions)`: scalars, arrays and null only.
fn validate_extra_options(extra_options: &PhpArray) -> Result<(), Thrown> {
    for (option_key, option) in extra_options.iter() {
        match option {
            Value::Array(nested) => validate_extra_options(nested)?,
            Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {}
            _ => {
                return Err(Thrown::new(
                    "InvalidArgumentException",
                    format!(
                        "Extra option with key \"{}\" must be a scalar value, an array or null. Got \"{}\".",
                        String::from_utf8_lossy(&option_key.bytes()),
                        option.debug_type()
                    ),
                    0,
                ));
            }
        }
    }
    Ok(())
}

impl FormTypeExtensionInterface for AutocompleteChoiceTypeExtension {
    /// `getExtendedTypes()`.
    fn get_extended_types(&self) -> Vec<String> {
        vec![choice_type::CLASS.to_owned(), text_type::CLASS.to_owned()]
    }

    /// `finishView($view, $form, $options)`.
    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if !option(options, "autocomplete").is_truthy() {
            view.set_var("uses_autocomplete", Value::Bool(false));
            return Ok(());
        }

        let mut attr = match view.vars().get(&Key::from("attr")) {
            Some(Value::Array(attr)) => attr.clone(),
            _ => PhpArray::new(),
        };

        let controllers = attr
            .get(&Key::from("data-controller"))
            .and_then(Value::to_php_string)
            .unwrap_or_default();
        let controllers = format!("{} {CONTROLLER_NAME}", controllers.to_string_lossy());
        attr.insert(
            Key::from("data-controller"),
            Value::from(controllers.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])),
        );

        let mut values = PhpArray::new();
        let autocomplete_url = option(options, "autocomplete_url");
        if autocomplete_url.is_truthy() {
            values.insert(Key::from("url"), autocomplete_url);
        } else {
            let config = form.get_config();
            if config.has_attribute("autocomplete_url") {
                values.insert(
                    Key::from("url"),
                    config.get_attribute("autocomplete_url", Value::Null),
                );
            }
        }

        if option(options, "options_as_html").is_truthy() {
            values.insert(Key::from("options-as-html"), Value::from(""));
        }
        if option(options, "allow_options_create").is_truthy() {
            values.insert(Key::from("allow-options-create"), Value::from(""));
        }
        let tom_select_options = option(options, "tom_select_options");
        if tom_select_options.is_truthy() {
            let json = json_encode(&tom_select_options, 0, 512)
                .ok()
                .and_then(|encoded| encoded.json)
                .map_or(Value::Bool(false), |json| Value::from(json.as_str()));
            values.insert(Key::from("tom-select-options"), json);
        }
        let max_results = option(options, "max_results");
        if max_results.is_truthy() {
            values.insert(Key::from("max-results"), max_results);
        }
        let max_options = option(options, "max_options");
        if !max_options.is_null() {
            values.insert(Key::from("max-options"), max_options);
        }
        let min_characters = option(options, "min_characters");
        if min_characters.is_truthy() {
            values.insert(Key::from("min-characters"), min_characters);
        }
        let extra_options = option(options, "extra_options");
        if extra_options.is_truthy() {
            let url = values
                .get(&Key::from("url"))
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            let extra_options = match extra_options {
                Value::Array(extra_options) => extra_options,
                _ => PhpArray::new(),
            };
            let url = self
                .get_url_with_extra_options(&url.to_string_lossy(), &extra_options)
                .map_err(Error::php)?;
            values.insert(Key::from("url"), Value::from(url.as_str()));
        }

        for (name, option_name) in [
            ("loading-more-text", "loading_more_text"),
            ("no-results-found-text", "no_results_found_text"),
            ("no-more-results-text", "no_more_results_text"),
            ("create-option-text", "create_option_text"),
        ] {
            let text = self
                .trans(&option(options, option_name))
                .map_err(Error::php)?;
            values.insert(Key::from(name), text);
        }
        values.insert(Key::from("preload"), option(options, "preload"));

        if option(options, "reset_on_focus").is_truthy() {
            values.insert(Key::from("reset-on-focus"), Value::from(""));
        }

        for (name, value) in values.iter() {
            let name = String::from_utf8_lossy(&name.bytes()).into_owned();
            attr.insert(
                Key::from(format!("data-{CONTROLLER_NAME}-{name}-value")),
                value.clone(),
            );
        }

        view.set_var("uses_autocomplete", Value::Bool(true));
        view.set_var("attr", Value::Array(attr));
        Ok(())
    }

    /// `configureOptions($resolver)`.
    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let defaults: [(&str, Value); 15] = [
            ("autocomplete", Value::Bool(false)),
            ("autocomplete_url", Value::Null),
            ("tom_select_options", Value::Array(PhpArray::new())),
            ("options_as_html", Value::Bool(false)),
            ("allow_options_create", Value::Bool(false)),
            ("loading_more_text", Value::from("Loading more results...")),
            ("no_results_found_text", Value::from("No results found")),
            ("no_more_results_text", Value::from("No more results")),
            ("create_option_text", Value::from("Add %placeholder%...")),
            ("min_characters", Value::Null),
            ("max_results", Value::Int(10)),
            ("max_options", Value::Null),
            ("preload", Value::from("focus")),
            ("reset_on_focus", Value::Bool(false)),
            ("extra_options", Value::Array(PhpArray::new())),
        ];
        resolver
            .set_defaults(defaults.map(|(name, value)| (name, DefaultValue::Value(value))))
            .map_err(|e| options_error(&e))?;

        resolver
            .set_allowed_types("max_options", ["int", "null"])
            .map_err(|e| options_error(&e))?;

        resolver
            .set_normalizer(
                "preload",
                OptionClosure::new(|_options, value| {
                    Ok(match value {
                        Value::Bool(true) => Value::from("true"),
                        Value::Bool(false) => Value::from("false"),
                        value => value,
                    })
                }),
            )
            .map_err(|e| options_error(&e))?;
        Ok(())
    }

    fn class(&self) -> &'static str {
        CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
