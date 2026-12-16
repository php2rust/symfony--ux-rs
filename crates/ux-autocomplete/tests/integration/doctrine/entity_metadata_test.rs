//! `EntityMetadataTest` (`testIsEmbeddedClassProperty()` is incomplete
//! upstream).
//!
//! Upstream: symfony/ux-autocomplete tests/Integration/Doctrine/EntityMetadataTest.php

use php_value::compare::loose_equals;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_framework_bundle::test::kernel_test_case::KernelTestCase;
use symfony_ux_autocomplete::dependency_injection::service_objects::entity_metadata_factory_of;
use symfony_ux_autocomplete::doctrine::entity_metadata::EntityMetadata;

use crate::fixtures::entity::{PRODUCT, call};
use crate::fixtures::factory::{create_one, product_factory};
use crate::foundry::fail;
use crate::integration::{test_service, with_foundry};
use crate::test_kernel::Hooks;

const CLASS: &str = "Symfony\\UX\\Autocomplete\\Tests\\Integration\\Doctrine\\EntityMetadataTest";

/// `getMetadata()`.
fn get_metadata(case: &KernelTestCase<Hooks>) -> EntityMetadata {
    entity_metadata_factory_of(&test_service(
        case,
        "ux.autocomplete.entity_metadata_factory",
    ))
    .expect("an EntityMetadataFactory")
    .create(PRODUCT)
    .unwrap_or_else(|e| panic!("{}", fail(&e)))
}

/// `$array[$key]`, after `assertArrayHasKey($key, $array)`.
fn entry(array: &PhpArray, key: impl Into<Key>) -> Value {
    let key = key.into();
    array
        .get(&key)
        .cloned()
        .unwrap_or_else(|| panic!("no key {key:?} in {array:?}"))
}

#[test]
fn testGetAllPropertyNames() {
    with_foundry(CLASS, |case| {
        assert_eq!(
            get_metadata(case).get_all_property_names(),
            ["id", "name", "description", "price", "isEnabled"]
        );
    });
}

#[test]
fn testIsAssociation() {
    with_foundry(CLASS, |case| {
        let metadata = get_metadata(case);
        assert!(!metadata.is_association("name"));
        assert!(metadata.is_association("category"));
    });
}

#[test]
fn testGetIdValue() {
    with_foundry(CLASS, |case| {
        let product = create_one(product_factory(), PhpArray::new());
        let id = call(&Value::Object(product.clone()), "getId", &[]).expect("getId()");
        let id_value = get_metadata(case)
            .get_id_value(&product)
            .unwrap_or_else(|e| panic!("{}", fail(&e)));
        // assertEquals(): the int id equals its string
        assert!(loose_equals(&id, &Value::String(id_value)));
    });
}

#[test]
fn testGetPropertyDataType() {
    with_foundry(CLASS, |case| {
        let metadata = get_metadata(case);
        assert_eq!(
            metadata.get_property_data_type("name").expect("name"),
            "string"
        );
        // ORM 3.*  ClassMetadata::MANY_TO_ONE (assertEquals(2, ...))
        assert!(loose_equals(
            &Value::Int(2),
            &Value::from(
                metadata
                    .get_property_data_type("category")
                    .expect("category")
                    .as_str()
            )
        ));
    });
}

#[test]
fn testGetFieldMetadata() {
    with_foundry(CLASS, |case| {
        let name_metadata = get_metadata(case)
            .get_field_metadata("name")
            .unwrap_or_else(|e| panic!("{}", fail(&e)));
        let expected = php_array! {
            "fieldName" => "name",
            "type" => "string",
            "scale" => Value::Null,
            "length" => Value::Null,
            "unique" => false,
            "nullable" => false,
            "precision" => Value::Null,
            "columnName" => "name",
        };
        for (key, value) in expected.iter() {
            let actual = entry(&name_metadata, key.clone());
            assert!(actual.identical(value), "{key:?}: {actual:?}");
        }
    });
}

#[test]
fn testGetAssociationMetadata() {
    with_foundry(CLASS, |case| {
        let metadata = get_metadata(case)
            .get_association_metadata("category")
            .unwrap_or_else(|e| panic!("{}", fail(&e)));
        let expected = php_array! {
            "fieldName" => "category",
            "inversedBy" => "products",
            "targetEntity" => "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Entity\\Category",
            "fetch" => 2,
            "isOwningSide" => true,
            "sourceEntity" => "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Entity\\Product",
            "sourceToTargetKeyColumns" => php_array! { "category_id" => "id" },
            "targetToSourceKeyColumns" => php_array! { "id" => "category_id" },
            "orphanRemoval" => false,
        };

        for (key, val) in expected.iter() {
            let actual = entry(&metadata, key.clone());
            let Value::Array(val) = val else {
                assert!(loose_equals(&actual, val), "{key:?}: {actual:?}");
                continue;
            };
            let actual = actual.as_array().cloned().unwrap_or_default();
            for (k, v) in val.iter() {
                assert!(loose_equals(&entry(&actual, k.clone()), v), "{key:?}.{k:?}");
            }
        }

        let join_columns = entry(&metadata, "joinColumns");
        let join_columns = join_columns.as_array().expect("joinColumns");
        assert_eq!(join_columns.len(), 1);
        let expected_join_column = php_array! {
            "name" => "category_id",
            "columnDefinition" => Value::Null,
            "unique" => false,
            "nullable" => true,
            "referencedColumnName" => "id",
        };
        let column_metadata = entry(join_columns, 0);
        let column_metadata = column_metadata.as_array().expect("a join column");
        for (key, val) in expected_join_column.iter() {
            let actual = entry(column_metadata, key.clone());
            // Doctrine 3.0 changed the way it determines 'nullable' for join columns
            if *key == Key::from("nullable") {
                assert!(matches!(actual, Value::Bool(_)), "nullable: {actual:?}");
                continue;
            }
            assert!(actual.identical(val), "{key:?}: {actual:?}");
        }
    });
}
