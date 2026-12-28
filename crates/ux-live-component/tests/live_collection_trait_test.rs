//! Port of tests/Unit/LiveCollectionTraitTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/LiveCollectionTraitTest.php

use php_value::serialize::serialize;
use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_property_access::PropertyAccess;
use symfony_ux_live_component::live_collection_trait::LiveCollectionTrait;

/// `new class($form) { use LiveCollectionTrait; ... }`.
struct Component {
    form_name: String,
    form_values: PhpArray,
    live_collection_removed_keys: PhpArray,
}

impl LiveCollectionTrait for Component {
    fn form_name(&self) -> &str {
        &self.form_name
    }

    fn form_values_mut(&mut self) -> &mut PhpArray {
        &mut self.form_values
    }

    fn live_collection_removed_keys_mut(&mut self) -> &mut PhpArray {
        &mut self.live_collection_removed_keys
    }
}

/// `createComponent($postedFormData)`: the first key is the form name,
/// its value the form values.
fn create_component(posted_form_data: &PhpArray) -> Component {
    let (name, values) = posted_form_data.iter().next().expect("a form");
    let Value::Array(values) = values else {
        panic!("form values are an array");
    };
    Component {
        form_name: String::from_utf8_lossy(&name.to_value().to_php_string().unwrap_or_default())
            .into_owned(),
        form_values: values.clone(),
        live_collection_removed_keys: PhpArray::new(),
    }
}

/// `self::assertSame($expectedFormData[$component->formName],
/// $component->formValues)`: the same keys, values and order.
fn assert_same_form_values(expected_form_data: &PhpArray, component: &Component) {
    let expected = expected_form_data
        .get(&Key::from(component.form_name.as_str()))
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        serialize(&expected),
        serialize(&Value::Array(component.form_values.clone()))
    );
}

/// `[]`.
fn empty() -> PhpArray {
    PhpArray::new()
}

#[rstest]
#[case::unnamed_parent_form(
    php_array!["" => php_array!["collectionName" => Value::Null]],
    "collectionName",
    php_array!["" => php_array!["collectionName" => php_array![0 => empty()]]],
)]
#[case::named_parent_null_value(
    php_array!["parentName" => php_array!["collectionName" => Value::Null]],
    "parentName[collectionName]",
    php_array!["parentName" => php_array!["collectionName" => php_array![0 => empty()]]],
)]
#[case::named_parent_empty_array_value(
    php_array!["parentName" => php_array!["collectionName" => empty()]],
    "parentName[collectionName]",
    php_array!["parentName" => php_array!["collectionName" => php_array![0 => empty()]]],
)]
#[case::deep_array(
    php_array!["foo" => php_array!["bar" => php_array!["baz" => empty()]]],
    "foo[bar][baz]",
    php_array!["foo" => php_array!["bar" => php_array!["baz" => php_array![0 => empty()]]]],
)]
#[case::has_items_already(
    php_array!["foo" => php_array!["bar" => php_array![0 => empty(), 1 => empty()]]],
    "foo[bar]",
    php_array!["foo" => php_array!["bar" => php_array![0 => empty(), 1 => empty(), 2 => empty()]]],
)]
fn testAddCollectionItem(
    #[case] posted_form_data: PhpArray,
    #[case] collection_field_name: &str,
    #[case] expected_form_data: PhpArray,
) {
    let mut component = create_component(&posted_form_data);

    component
        .add_collection_item(
            &PropertyAccess::create_property_accessor(),
            collection_field_name,
        )
        .unwrap();

    assert_same_form_values(&expected_form_data, &component);
}

#[rstest]
fn testAddCollectionItemDoesNotReusePreviouslyRemovedIndex() {
    let mut component = create_component(&php_array!["" => php_array![
        "items" => php_array![0 => empty(), 1 => empty(), 2 => empty()],
    ]]);
    let property_accessor = PropertyAccess::create_property_accessor();

    component
        .remove_collection_item(&property_accessor, "items", 2)
        .unwrap();
    component
        .add_collection_item(&property_accessor, "items")
        .unwrap();

    assert_same_form_values(
        &php_array!["" => php_array![
            "items" => php_array![0 => empty(), 1 => empty(), 3 => empty()],
        ]],
        &component,
    );
}

#[rstest]
#[case::unnamed_parent_form(
    php_array!["" => php_array!["collectionName" => php_array![0 => empty()]]],
    "collectionName",
    0,
    php_array!["" => php_array!["collectionName" => empty()]],
)]
#[case::named_parent(
    php_array!["parentName" => php_array!["collectionName" => php_array![0 => empty()]]],
    "parentName[collectionName]",
    0,
    php_array!["parentName" => php_array!["collectionName" => empty()]],
)]
#[case::deep_array(
    php_array!["foo" => php_array!["bar" => php_array!["baz" => php_array![0 => empty()]]]],
    "foo[bar][baz]",
    0,
    php_array!["foo" => php_array!["bar" => php_array!["baz" => empty()]]],
)]
#[case::middle_item(
    php_array!["foo" => php_array!["bar" => php_array![0 => empty(), 1 => empty(), 2 => empty()]]],
    "foo[bar]",
    1,
    php_array!["foo" => php_array!["bar" => php_array![0 => empty(), 2 => empty()]]],
)]
fn testRemoveCollectionItem(
    #[case] posted_form_data: PhpArray,
    #[case] collection_field_name: &str,
    #[case] index: i64,
    #[case] expected_form_data: PhpArray,
) {
    let mut component = create_component(&posted_form_data);

    component
        .remove_collection_item(
            &PropertyAccess::create_property_accessor(),
            collection_field_name,
            index,
        )
        .unwrap();

    assert_same_form_values(&expected_form_data, &component);
}
