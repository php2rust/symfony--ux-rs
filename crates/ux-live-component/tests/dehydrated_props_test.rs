//! Port of tests/Unit/Util/DehydratedPropsTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Util/DehydratedPropsTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_ux_live_component::util::dehydrated_props::DehydratedProps;

#[rstest]
fn testDataIsBuiltCorrectly() {
    let mut dehydrated_props = DehydratedProps::new();
    dehydrated_props.add_prop_value("firstName", "Ryan");
    dehydrated_props.add_prop_value(
        "address",
        php_array!["street" => "123 Main St", "city" => "New York"],
    );
    dehydrated_props.add_prop_value("product", 5);

    dehydrated_props.add_nested_prop("address", "city", "New York");
    dehydrated_props.add_nested_prop("product", "name", "marshmallows");
    dehydrated_props.add_nested_prop("product", "price", "25.99");
    dehydrated_props.add_nested_prop("product", "category.title", "campfire food");

    assert_eq!(
        &php_array![
            "firstName" => "Ryan",
            "address" => php_array!["street" => "123 Main St", "city" => "New York"],
            "product" => 5,
            "address.city" => "New York",
            "product.name" => "marshmallows",
            "product.price" => "25.99",
            "product.category.title" => "campfire food",
        ],
        dehydrated_props.get_props()
    );

    // now reverse the process
    let props_from_array =
        DehydratedProps::create_from_props_array(dehydrated_props.get_props().clone());
    assert_eq!(dehydrated_props.get_props(), props_from_array.get_props());
}

#[rstest]
fn testRemovePropValue() {
    let mut props = DehydratedProps::new();
    props.add_prop_value("firstName", "Ryan");
    props.add_prop_value("lastName", "Weaver");
    props.remove_prop_value("firstName");
    assert_eq!(&php_array!["lastName" => "Weaver"], props.get_props());
}

#[rstest]
fn testGetAndHasPropValue() {
    let mut props = DehydratedProps::new();
    props.add_prop_value("firstName", "Ryan");
    props.add_prop_value("lastName", "Weaver");
    assert!(props.has_prop_value("firstName"));
    assert!(!props.has_prop_value("middleName"));
    assert_eq!(
        Value::from("Ryan"),
        props.get_prop_value("firstName", Value::Null)
    );
    assert_eq!(Value::Null, props.get_prop_value("middleName", Value::Null));
}

#[rstest]
fn testGetAndHasNestedPathValue() {
    let mut props = DehydratedProps::new();
    props.add_prop_value("student", "11");
    props.add_nested_prop("student", "firstName", "Ryan");
    props.add_nested_prop("student", "lastName", "Weaver");

    assert!(props.has_nested_path_value("student", "firstName"));
    assert!(!props.has_nested_path_value("student", "middleName"));
    assert_eq!(
        Value::from("Ryan"),
        props.get_nested_path_value("student", "firstName").unwrap()
    );

    props.add_prop_value("product", "9");
    props.add_nested_prop("product", "category.name", "Campfire Food");
    assert!(props.has_nested_path_value("product", "category.name"));
    assert_eq!(
        Value::from("Campfire Food"),
        props
            .get_nested_path_value("product", "category.name")
            .unwrap()
    );
}

#[rstest]
fn testCreateFromUpdatedArray() {
    let actual = DehydratedProps::create_from_updated_array(&php_array![
        "isPublic" => true,
        "student" => 10,
        "student.firstName" => "Ryan",
        "student.lastName" => "Weaver",
        "product.name" => "Smores",
        "product.category.name" => "Campfire Food",
    ]);

    let mut expected = DehydratedProps::new();
    expected.add_prop_value("isPublic", true);
    expected.add_prop_value("student", 10);
    expected.add_nested_prop("student", "firstName", "Ryan");
    expected.add_nested_prop("student", "lastName", "Weaver");
    expected.add_nested_prop("product", "name", "Smores");
    expected.add_nested_prop("product", "category.name", "Campfire Food");

    assert_eq!(expected, actual);
}

#[rstest]
fn testGetNestedPathsForProperty() {
    let props = DehydratedProps::create_from_updated_array(&php_array![
        "invoice.number" => "123",
        "invoice.lineItems.0.quantity" => 1,
        "invoice.lineItems.1.price" => 300,
        "invoice.linesItems.2" => php_array!["quantity" => 5, "price" => 100],
    ]);

    let actual = props.get_nested_paths_for_property("invoice");
    assert_eq!(
        vec![
            "number",
            "lineItems.0.quantity",
            "lineItems.1.price",
            "linesItems.2"
        ],
        actual
    );
}

#[rstest]
fn testCalculateUnexpectedWritablePaths() {
    let props = DehydratedProps::create_from_updated_array(&php_array![
        "product.tags" => PhpArray::list([Value::from("pretzels"), Value::from("nonsense")]),
        "product.name" => "bananas",
    ]);

    assert_eq!(
        Vec::<String>::new(),
        props.calculate_unexpected_nested_paths_for_property("product", &["tags", "name"])
    );
    assert_eq!(
        Vec::<String>::new(),
        props.calculate_unexpected_nested_paths_for_property("product", &["tags", "name", "other"])
    );
    assert_eq!(
        vec!["name"],
        props.calculate_unexpected_nested_paths_for_property("product", &["tags"])
    );
    assert_eq!(
        vec!["tags"],
        props.calculate_unexpected_nested_paths_for_property("product", &["tags.0", "name"])
    );
}
