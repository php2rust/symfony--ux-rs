//! `EntitySearchUtilTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Integration/Doctrine/EntitySearchUtilTest.php

use php_value::{Object, PhpArray, Value, php_array};
use php2rust_doctrine_orm::run_now::run_now;
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_framework_bundle::test::kernel_test_case::KernelTestCase;
use symfony_ux_autocomplete::dependency_injection::service_objects::entity_search_util_of;
use symfony_ux_autocomplete::doctrine::doctrine_registry_wrapper::DoctrineRegistryWrapper;

use crate::fixtures::entity::PRODUCT;
use crate::fixtures::factory::{category_factory, create_one, product_factory};
use crate::foundry::fail;
use crate::integration::{test_service, with_foundry};
use crate::test_kernel::Hooks;

const CLASS: &str = "Symfony\\UX\\Autocomplete\\Tests\\Integration\\Doctrine\\EntitySearchUtilTest";

/// `ProductFactory::createOne($attributes)`.
fn product(attributes: PhpArray) -> Object {
    create_one(product_factory(), attributes)
}

/// `assertSame($expected, $results)` for a list of entities.
#[track_caller]
fn assert_same(expected: &[&Object], results: &[Object]) {
    assert_eq!(expected.len(), results.len(), "{results:?}");
    for (expected, result) in expected.iter().zip(results) {
        assert!(
            Value::Object((*expected).clone()).identical(&Value::Object(result.clone())),
            "{results:?}"
        );
    }
}

/// `callAddSearchClass($search, $searchableProperties)`.
fn call_add_search_class(
    case: &KernelTestCase<Hooks>,
    search: &str,
    searchable_properties: Option<&[&str]>,
) -> Vec<Object> {
    let registry =
        ManagerRegistryObject::of(&test_service(case, "doctrine")).expect("a ManagerRegistry");
    let repository = DoctrineRegistryWrapper::new(Some(registry))
        .get_repository(PRODUCT)
        .unwrap_or_else(|e| panic!("{}", fail(&e)));
    let mut query_builder = repository
        .create_query_builder("prod", None)
        .unwrap_or_else(|e| panic!("{}", fail(&e)));

    let search_util =
        entity_search_util_of(&test_service(case, "ux.autocomplete.entity_search_util"))
            .expect("an EntitySearchUtil");
    let searchable_properties: Option<Vec<String>> = searchable_properties
        .map(|properties| properties.iter().map(|p| (*p).to_owned()).collect());
    search_util
        .add_search_clause(
            &mut query_builder,
            search,
            PRODUCT,
            searchable_properties.as_deref(),
        )
        .unwrap_or_else(|e| panic!("{}", fail(&e)));

    let query = query_builder
        .get_query()
        .unwrap_or_else(|e| panic!("{}", fail(&e)));
    let results = run_now(query.execute(None, None)).unwrap_or_else(|e| panic!("{}", fail(&e)));
    results
        .as_array()
        .expect("a list")
        .values()
        .map(|entity| entity.as_object().cloned().expect("an entity"))
        .collect()
}

#[test]
fn testItCreatesBasicStringSearchQuery() {
    with_foundry(CLASS, |case| {
        let prod1 = product(php_array! { "name" => "bar prod1" });
        let prod2 = product(php_array! { "name" => "foo prod2" });
        product(php_array! { "name" => "baz thing3" });
        let prod4 = product(php_array! { "description" => "all about prod 4" });

        let results = call_add_search_class(case, "prod", None);
        assert_same(&[&prod1, &prod2, &prod4], &results);
    });
}

#[test]
fn testItSearchesOnCorrectFields() {
    with_foundry(CLASS, |case| {
        let prod1 = product(php_array! { "name" => "bar prod1" });
        product(php_array! { "description" => "foo prod2" });

        let results = call_add_search_class(case, "prod", Some(&["name"]));
        assert_same(&[&prod1], &results);
    });
}

#[test]
fn testItCanSearchOnRelationFields() {
    with_foundry(CLASS, |case| {
        let category1 = create_one(category_factory(), php_array! { "name" => "foods" });
        let category2 = create_one(category_factory(), php_array! { "name" => "toys" });
        let prod1 =
            product(php_array! { "name" => "pizza", "category" => Value::Object(category1) });
        let prod2 = product(
            php_array! { "name" => "toy food", "category" => Value::Object(category2.clone()) },
        );
        product(php_array! { "name" => "puzzle", "category" => Value::Object(category2) });

        let results = call_add_search_class(case, "food", Some(&["name", "category.name"]));
        assert_same(&[&prod1, &prod2], &results);
    });
}

#[test]
fn testItEscapesLikeWildcardsInTheQuery() {
    with_foundry(CLASS, |case| {
        let percent = product(php_array! { "name" => "100% legit" });
        let underscore = product(php_array! { "name" => "foo_bar" });
        let backslash = product(php_array! { "name" => "a\\b literal" });
        let bang = product(php_array! { "name" => "wow! deal" });
        product(php_array! { "name" => "unrelated thing" });

        // a literal "%" must match only the row that actually contains "%",
        // not every row (which is what an unescaped LIKE wildcard would do)
        assert_same(&[&percent], &call_add_search_class(case, "%", None));

        // same for "_"
        assert_same(&[&underscore], &call_add_search_class(case, "_", None));

        // a literal "\" must be treated as data, not as the LIKE escape char
        assert_same(&[&backslash], &call_add_search_class(case, "a\\b", None));

        // the LIKE escape char itself ("!") must be treated as data
        assert_same(&[&bang], &call_add_search_class(case, "wow!", None));

        // a normal substring search still works
        assert_same(&[&percent], &call_add_search_class(case, "legit", None));
    });
}
