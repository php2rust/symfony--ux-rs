//! Port of tests/Unit/Form/Type/LiveCollectionTypeTest.php
//! (`TypeTestCase`: a form factory with the core extension; the type is
//! made with `new LiveCollectionType()`, as the registry makes a class it
//! does not know).
//!
//! Upstream: symfony/ux-live-component tests/Unit/Form/Type/LiveCollectionTypeTest.php
#![expect(
    clippy::disallowed_types,
    reason = "a form type is shared (FormTypeRef is an Arc), as symfony-form's registry needs"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_form::extension::core::types::text_type;
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_form::form_type_interface::FormTypeRef;
use symfony_form::form_view::{FormViewRef, view_of};
use symfony_form::{form_registry, forms};
use symfony_ux_live_component::form::types::{LiveCollectionType, live_collection_type};

/// `TypeTestCase::setUp()`: `$this->factory`.
#[fixture]
fn factory() -> FormFactoryRef {
    form_registry::register_type(live_collection_type::CLASS, || -> FormTypeRef {
        Arc::new(LiveCollectionType)
    });
    forms::create_form_factory()
}

/// `$view->vars[$name]`, a view.
fn view_var(view: &FormViewRef, name: &str) -> FormViewRef {
    view_of(&view.var(name)).unwrap_or_else(|| panic!("no {name} view"))
}

/// `$view->vars['block_prefixes']`.
fn block_prefixes(view: &FormViewRef) -> Value {
    view.var("block_prefixes")
}

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|&v| Value::from(v))))
}

/// `createNamed($name, LiveCollectionType::class, $data, $options)->createView()`.
fn create_view(
    factory: &FormFactoryRef,
    name: &str,
    data: Value,
    options: PhpArray,
) -> FormViewRef {
    factory
        .create_named(name, live_collection_type::CLASS, data, options)
        .expect("createNamed()")
        .create_view(None)
        .expect("createView()")
}

#[rstest]
fn testAddButtonPrototypeDefaultBlockPrefixes(factory: FormFactoryRef) {
    let collection_view = create_view(
        &factory,
        "fields",
        Value::Array(PhpArray::new()),
        php_array! { "allow_add" => true },
    );

    let expected_block_prefixes = list(&["button", "live_collection_button_add", "_fields_add"]);

    assert_eq!(0, collection_view.count());
    assert!(
        expected_block_prefixes
            .identical(&block_prefixes(&view_var(&collection_view, "button_add")))
    );
}

#[rstest]
fn testAddButtonPrototypeBlockPrefixesWithCustomBlockPrefix(factory: FormFactoryRef) {
    let collection_view = create_view(
        &factory,
        "fields",
        Value::Array(PhpArray::new()),
        php_array! {
            "allow_add" => true,
            "button_add_options" => php_array! { "block_prefix" => "custom_prefix" },
        },
    );

    let expected_block_prefixes = list(&[
        "button",
        "live_collection_button_add",
        "custom_prefix",
        "_fields_add",
    ]);

    assert_eq!(0, collection_view.count());
    assert!(
        expected_block_prefixes
            .identical(&block_prefixes(&view_var(&collection_view, "button_add")))
    );
}

/// `$collectionView['tags']->vars['button_delete']->vars['block_prefixes']`.
fn delete_button_prefixes(collection_view: &FormViewRef) -> Value {
    let entry = collection_view
        .offset_get("tags")
        .expect("$collectionView['tags']");
    block_prefixes(&view_var(&entry, "button_delete"))
}

#[rstest]
fn testDeleteButtonPrototypeDefaultBlockPrefixes(factory: FormFactoryRef) {
    let collection_view = create_view(
        &factory,
        "tags",
        Value::Array(php_array! { "tags" => "tag01" }),
        php_array! {
            "entry_type" => text_type::CLASS,
            "allow_delete" => true,
        },
    );

    let expected_block_prefixes = list(&[
        "button",
        "live_collection_button_delete",
        "_tags_entry_delete",
    ]);

    assert_eq!(1, collection_view.count());
    assert!(expected_block_prefixes.identical(&delete_button_prefixes(&collection_view)));
}

#[rstest]
fn testDeleteButtonPrototypeBlockPrefixesWithCustomBlockPrefix(factory: FormFactoryRef) {
    let collection_view = create_view(
        &factory,
        "tags",
        Value::Array(php_array! { "tags" => "tag01" }),
        php_array! {
            "entry_type" => text_type::CLASS,
            "allow_delete" => true,
            "button_delete_options" => php_array! { "block_prefix" => "custom_prefix" },
        },
    );

    let expected_block_prefixes = list(&[
        "button",
        "live_collection_button_delete",
        "custom_prefix",
        "_tags_entry_delete",
    ]);

    assert_eq!(1, collection_view.count());
    assert!(expected_block_prefixes.identical(&delete_button_prefixes(&collection_view)));
}
