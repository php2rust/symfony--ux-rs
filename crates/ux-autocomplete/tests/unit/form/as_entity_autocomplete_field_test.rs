//! Port of `AsEntityAutocompleteFieldTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Unit/Form/AsEntityAutocompleteFieldTest.php

use rstest::rstest;
use symfony_ux_autocomplete::form::as_autocomplete_field::{AsAutocompleteField, ENTITY_CLASS};

/// `ProductType::class`.
const PRODUCT_TYPE: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\ProductType";

#[rstest]
#[case::as_entity_autocomplete_field("as_entity_autocomplete_field", ENTITY_CLASS)]
#[case::product_type("product_type", PRODUCT_TYPE)]
#[case::bar("bar", "Bar")]
#[case::foo_bar("foo_bar", "FooBar")]
#[case::namespaced("foo_bar", "Foo\\FooBar")]
#[case::deeply_namespaced("foo_bar", "Foo\\Bar\\FooBar")]
fn testShortName(#[case] short_name: &str, #[case] class_name: &str) {
    assert_eq!(short_name, AsAutocompleteField::short_name(class_name));
}
