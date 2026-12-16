//! `WiringTest`: the services of the kernel, with `disableForms()`.
//!
//! Upstream: symfony/ux-autocomplete tests/Integration/WiringTest.php

use std::rc::Rc;

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_ux_autocomplete::AutocompleteResults;
use symfony_ux_autocomplete::dependency_injection::service_objects::{
    autocompleter_of, results_executor_of,
};

use crate::fixtures::factory::{category_factory, create_many, create_one, product_factory};
use crate::fixtures::{
    CUSTOM_GROUP_BY_PRODUCT_AUTOCOMPLETER, CUSTOM_GROUP_BY_TRANSLATED_PRODUCT_AUTOCOMPLETER,
    CUSTOM_PRODUCT_AUTOCOMPLETER,
};
use crate::foundry::{FoundryTest, fail};
use symfony_framework_bundle::test::kernel_test_case::TestKernel as BootedKernel;

use crate::test_kernel::{kernel_test_case, new_kernel, one_at_a_time};

const CLASS: &str = "Symfony\\UX\\Autocomplete\\Tests\\Integration\\WiringTest";

/// A service of `kernel`'s container.
fn service(kernel: &BootedKernel, id: &str) -> Value {
    kernel
        .get_container()
        .expect("getContainer()")
        .get(id, InvalidBehavior::Exception)
        .expect(id)
        .unwrap_or_else(|| panic!("no {id} service"))
}

/// `$executor->fetchResults($container->get($autocompleter), '', $page)`.
fn fetch_results(kernel: &BootedKernel, autocompleter: &str, page: i64) -> AutocompleteResults {
    let executor = results_executor_of(&service(kernel, "public.results_executor"))
        .expect("an AutocompleteResultsExecutor");
    let autocompleter =
        autocompleter_of(&service(kernel, autocompleter)).expect("an autocompleter");
    executor
        .fetch_results(&autocompleter, "", page)
        .unwrap_or_else(|e| panic!("{}", fail(&e)))
}

/// Runs `test` with the database reset and Foundry booted.
fn with_foundry(test: impl FnOnce()) {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(CLASS));
    let foundry = FoundryTest::new(CLASS, &case);
    test();
    drop(foundry);
    case.ensure_kernel_shutdown().expect("ensureKernelShutdown()");
}

/// Two categories and three products of them.
fn foods_and_toys() {
    let category1 = create_one(category_factory(), php_array! { "name" => "foods" });
    let category2 = create_one(category_factory(), php_array! { "name" => "toys" });
    for (name, category) in [
        ("pizza", &category1),
        ("toy food", &category2),
        ("puzzle", &category2),
    ] {
        create_one(
            product_factory(),
            php_array! { "name" => name, "category" => Value::Object(category.clone()) },
        );
    }
}

/// `['value' => $value, 'label' => $label]`.
fn optgroup(value: &str, label: &str) -> PhpArray {
    php_array! { "value" => value, "label" => label }
}

#[test]
fn testWiringWithoutForm() {
    with_foundry(|| {
        let kernel = new_kernel(false);
        create_many(product_factory(), 3, PhpArray::new());
        let data = fetch_results(&kernel, CUSTOM_PRODUCT_AUTOCOMPLETER, 1);
        assert_eq!(data.results.len(), 3);
        assert!(!data.has_next_page);
    });
}

#[test]
fn testWiringWithManyResults() {
    with_foundry(|| {
        let kernel = new_kernel(false);
        create_many(product_factory(), 22, PhpArray::new());
        for (page, count, has_next_page) in [(1, 10, true), (2, 10, true), (3, 2, false), (4, 0, false)]
        {
            let data = fetch_results(&kernel, CUSTOM_PRODUCT_AUTOCOMPLETER, page);
            assert_eq!(data.results.len(), count, "page {page}");
            assert_eq!(data.has_next_page, has_next_page, "page {page}");
        }
    });
}

#[test]
fn testWiringWithoutFormAndGroupByOption() {
    with_foundry(|| {
        let kernel = new_kernel(false);
        foods_and_toys();
        let data = fetch_results(&kernel, CUSTOM_GROUP_BY_PRODUCT_AUTOCOMPLETER, 1);
        assert_eq!(data.results.len(), 3);
        assert_eq!(
            data.optgroups,
            vec![optgroup("foods", "foods"), optgroup("toys", "toys")]
        );
    });
}

#[test]
fn testWiringWithoutFormAndTranslatedGroupByOption() {
    with_foundry(|| {
        let kernel = new_kernel(false);
        foods_and_toys();
        let data = fetch_results(&kernel, CUSTOM_GROUP_BY_TRANSLATED_PRODUCT_AUTOCOMPLETER, 1);
        assert_eq!(data.results.len(), 3);
        // the label is translated, while the value stays untranslated so that it
        // keeps tying the results to their optgroup whatever the locale is
        assert_eq!(
            data.optgroups,
            vec![optgroup("foods", "Food & drinks"), optgroup("toys", "Toys")]
        );
        let foods = Value::Array(PhpArray::list([Value::from("foods")]));
        let toys = Value::Array(PhpArray::list([Value::from("toys")]));
        assert_eq!(data.results[0].get(&"group_by".into()), Some(&foods));
        assert_eq!(data.results[1].get(&"group_by".into()), Some(&toys));
    });
}
