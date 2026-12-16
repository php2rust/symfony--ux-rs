//! Port of `AutocompleteChoiceTypeExtensionTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Unit/Form/AutocompleteChoiceTypeExtensionTest.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_form::form_type_extension_interface::FormTypeExtensionInterface;
use symfony_options_resolver::OptionsResolver;
use symfony_ux_autocomplete::checksum::checksum_calculator::ChecksumCalculator;
use symfony_ux_autocomplete::form::autocomplete_choice_type_extension::AutocompleteChoiceTypeExtension;

#[test]
fn testOptionsAsHtmlStaysTrueWithoutAutocompleteUrl() {
    let resolved = resolve_options(&php_array!["options_as_html" => true]);

    assert_eq!(
        Some(&Value::Bool(true)),
        resolved.get(&Key::from("options_as_html"))
    );
}

#[test]
fn testOptionsAsHtmlCanBeTrueWithAutocompleteUrl() {
    let resolved = resolve_options(&php_array![
        "options_as_html" => true,
        "autocomplete_url" => "/path/to/autocomplete",
    ]);

    assert_eq!(
        Some(&Value::Bool(true)),
        resolved.get(&Key::from("options_as_html"))
    );
}

#[test]
fn testOptionsAsHtmlDefaultsToFalseWithAutocompleteUrl() {
    let resolved = resolve_options(&php_array!["autocomplete_url" => "/path/to/autocomplete"]);

    assert_eq!(
        Some(&Value::Bool(false)),
        resolved.get(&Key::from("options_as_html"))
    );
}

fn resolve_options(options: &PhpArray) -> PhpArray {
    let extension = AutocompleteChoiceTypeExtension::new(ChecksumCalculator::new("s3cr3t"), None);
    let resolver = OptionsResolver::new();
    extension.configure_options(&resolver).unwrap();

    resolver.resolve(options).unwrap()
}
