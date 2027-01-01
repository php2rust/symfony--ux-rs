//! Port of `AutocompleteFormTypePassTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Unit/DependencyInjection/AutocompleteFormTypePassTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry,
};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::definition::Definition;
use symfony_ux_autocomplete::autocompleter_registry;
use symfony_ux_autocomplete::dependency_injection::autocomplete_form_type_pass::{
    AUTOCOMPLETE_FIELD_TAG, AUTOCOMPLETER_TAG, AutocompleteFormTypePass,
    ENTITY_AUTOCOMPLETE_FIELD_TAG,
};
use symfony_ux_autocomplete::form::as_autocomplete_field::{
    AsAutocompleteField, ENTITY_CLASS, Kind, declare_class_attribute,
};

use crate::fixtures::form::{CATEGORY_AUTOCOMPLETE_TYPE, COLOR_AUTOCOMPLETE_TYPE};
use crate::fixtures::{self, ALTERNATE_ROUTE_AUTOCOMPLETE_TYPE, IN_MEMORY_COLOR_AUTOCOMPLETER};

/// `DeprecatedRouteAliasAutocompleteType::class`.
const DEPRECATED_ROUTE_ALIAS_AUTOCOMPLETE_TYPE: &str = "Symfony\\UX\\Autocomplete\\Tests\\Unit\\DependencyInjection\\DeprecatedRouteAliasAutocompleteType";

/// A container with the services that the pass changes.
#[fixture]
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::default();
    let _ = container.set_definition(
        "ux.autocomplete.autocompleter_registry",
        Definition::new(Some(autocompleter_registry::CLASS), PhpArray::new()),
    );
    for id in [
        "ux.autocomplete.wrapped_entity_type_autocompleter",
        "ux.autocomplete.wrapped_choice_type_autocompleter",
    ] {
        let definition = Definition::default();
        definition
            .set_abstract(true)
            .set_arguments(PhpArray::list([Value::Null]));
        container.set_definition(id, definition).unwrap();
    }
    container
}

/// The form types of a shop have their attributes in the class registry.
#[rstest]
#[case::alias_and_route(
    php_array!["alias" => "shop_products", "route" => "shop_autocomplete"],
    "shop_products",
    "shop_autocomplete"
)]
#[case::by_position(
    php_array!["shop_products", "shop_autocomplete"],
    "shop_products",
    "shop_autocomplete"
)]
#[case::defaults(php_array![], "product_type", "ux_autocomplete")]
fn a_field_has_the_attribute_of_its_class_in_the_registry(
    mut container: ContainerBuilder,
    #[case] arguments: PhpArray,
    #[case] alias: &str,
    #[case] route: &str,
) {
    const CLASS: &str = "App\\Form\\ProductType";
    let mut class = ClassMetadata::class(CLASS);
    class.attributes.push(AttributeMetadata {
        class: ENTITY_CLASS.to_owned(),
        arguments,
    });
    let mut classes = ClassRegistry::clone(&container.class_registry());
    classes.add_class(class);
    container.set_class_registry(classes.into());
    let definition = Definition::new(Some(CLASS), PhpArray::new());
    definition
        .add_tag("form.type", PhpArray::new())
        .add_tag(ENTITY_AUTOCOMPLETE_FIELD_TAG, PhpArray::new());
    container.set_definition(CLASS, definition).unwrap();

    AutocompleteFormTypePass.process(&mut container).unwrap();

    let routes = container
        .get_definition("ux.autocomplete.autocompleter_registry")
        .unwrap()
        .argument(1)
        .unwrap();
    assert!(
        routes.identical(&Value::Array(php_array![alias => route])),
        "{routes:?}"
    );
}

#[test]
fn testItRegistersTheRouteOfEachField() {
    fixtures::declare();
    declare_class_attribute(
        DEPRECATED_ROUTE_ALIAS_AUTOCOMPLETE_TYPE,
        Kind::Entity,
        AsAutocompleteField::new(None, Some("ux_entity_autocomplete")),
    );

    let mut container = container();
    for (class, tag) in [
        (
            ALTERNATE_ROUTE_AUTOCOMPLETE_TYPE,
            ENTITY_AUTOCOMPLETE_FIELD_TAG,
        ),
        (CATEGORY_AUTOCOMPLETE_TYPE, ENTITY_AUTOCOMPLETE_FIELD_TAG),
        (
            DEPRECATED_ROUTE_ALIAS_AUTOCOMPLETE_TYPE,
            ENTITY_AUTOCOMPLETE_FIELD_TAG,
        ),
        (COLOR_AUTOCOMPLETE_TYPE, AUTOCOMPLETE_FIELD_TAG),
    ] {
        let definition = Definition::new(Some(class), PhpArray::new());
        definition
            .add_tag("form.type", PhpArray::new())
            .add_tag(tag, PhpArray::new());
        container.set_definition(class, definition).unwrap();
    }
    let definition = Definition::new(Some(IN_MEMORY_COLOR_AUTOCOMPLETER), PhpArray::new());
    definition.add_tag(AUTOCOMPLETER_TAG, php_array!["alias" => "in_memory_colors"]);
    container
        .set_definition(IN_MEMORY_COLOR_AUTOCOMPLETER, definition)
        .unwrap();

    AutocompleteFormTypePass.process(&mut container).unwrap();

    let routes = container
        .get_definition("ux.autocomplete.autocompleter_registry")
        .unwrap()
        .argument(1)
        .unwrap();
    assert!(
        routes.identical(&Value::Array(php_array![
            "alternate_route_autocomplete_type" => "ux_autocomplete_alternate",
            "category_autocomplete_type" => "ux_autocomplete",
            "deprecated_route_alias_autocomplete_type" => "ux_autocomplete",
            "color_autocomplete_type" => "ux_autocomplete",
        ])),
        "{routes:?}"
    );
}
