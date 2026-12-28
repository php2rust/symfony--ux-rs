//! The fixture classes of tests/Fixtures: their names, the attributes
//! [`declare()`] gives the form types, and the Rust constructors of the
//! services the kernel makes of them ([`register_classes`]).
//!
//! Upstream: none

pub mod autocompleter;
pub mod entity;
pub mod factory;
pub mod form;

use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_ux_autocomplete::form::as_autocomplete_field::{
    AsAutocompleteField, Kind, declare_class_attribute,
};

/// `CustomProductAutocompleter::class`.
pub const CUSTOM_PRODUCT_AUTOCOMPLETER: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Autocompleter\\CustomProductAutocompleter";
/// `ExcludedValuesProductAutocompleter::class`.
pub const EXCLUDED_VALUES_PRODUCT_AUTOCOMPLETER: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Autocompleter\\ExcludedValuesProductAutocompleter";
/// `CustomGroupByProductAutocompleter::class`.
pub const CUSTOM_GROUP_BY_PRODUCT_AUTOCOMPLETER: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Autocompleter\\CustomGroupByProductAutocompleter";
/// `CustomGroupByTranslatedProductAutocompleter::class`.
pub const CUSTOM_GROUP_BY_TRANSLATED_PRODUCT_AUTOCOMPLETER: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Autocompleter\\CustomGroupByTranslatedProductAutocompleter";
/// `CustomAttributesProductAutocompleter::class`.
pub const CUSTOM_ATTRIBUTES_PRODUCT_AUTOCOMPLETER: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Autocompleter\\CustomAttributesProductAutocompleter";
/// `InMemoryColorAutocompleter::class`.
pub const IN_MEMORY_COLOR_AUTOCOMPLETER: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Autocompleter\\InMemoryColorAutocompleter";

/// The form types' namespace.
const FORM: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\";
/// `AlternateRouteAutocompleteType::class`.
pub const ALTERNATE_ROUTE_AUTOCOMPLETE_TYPE: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\AlternateRouteAutocompleteType";
/// `CategoryWithPropertyNameAsCustomValue::class`.
pub const CATEGORY_WITH_PROPERTY_NAME_AS_CUSTOM_VALUE: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\CategoryWithPropertyNameAsCustomValue";
/// `CategoryWithCallbackAsCustomValue::class`.
pub const CATEGORY_WITH_CALLBACK_AS_CUSTOM_VALUE: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\CategoryWithCallbackAsCustomValue";

/// The form types' `#[AsEntityAutocompleteField]` and
/// `#[AsAutocompleteField]` attributes, for `getInstance()`.
pub fn declare() {
    declare_class_attribute(
        ALTERNATE_ROUTE_AUTOCOMPLETE_TYPE,
        Kind::Entity,
        AsAutocompleteField::new(None, Some("ux_autocomplete_alternate")),
    );
    for name in [
        "CategoryAutocompleteType",
        "CategoryNoChoiceLabelAutocompleteType",
        "CategoryWithCallbackAsCustomValue",
        "CategoryWithChoiceFilterAutocompleteType",
        "CategoryWithChoicesAutocompleteType",
        "CategoryWithDefaultExtraOptionsAutocompleteType",
        "CategoryWithFilterQueryAutocompleteType",
        "CategoryWithPreferredChoicesAutocompleteType",
        "CategoryWithPropertyNameAsCustomValue",
        "IngredientAutocompleteType",
        "ProductWithTagsAutocompleteType",
    ] {
        declare_class_attribute(
            &format!("{FORM}{name}"),
            Kind::Entity,
            AsAutocompleteField::new(None, None),
        );
    }
    for name in [
        "ColorAutocompleteType",
        "ColorWithChoiceLabelAutocompleteType",
        "ColorWithPreferredChoicesAutocompleteType",
    ] {
        declare_class_attribute(
            &format!("{FORM}{name}"),
            Kind::Choice,
            AsAutocompleteField::new(None, None),
        );
    }
}

/// The Rust constructors of the fixture services.
pub fn register_classes(registry: &mut ClassRegistry) {
    entity::declare();
    autocompleter::register_classes(registry);
    factory::register_classes(registry);
    form::register_classes(registry);
}
