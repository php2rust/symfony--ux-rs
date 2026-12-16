//! `AutocompleteResultsExecutorTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Integration/AutocompleteResultsExecutorTest.php

use php_value::{Value, php_array};
use symfony_ux_autocomplete::dependency_injection::service_objects::{
    autocompleter_of, results_executor_of,
};

use crate::fixtures::CUSTOM_ATTRIBUTES_PRODUCT_AUTOCOMPLETER;
use crate::fixtures::entity::call;
use crate::fixtures::factory::{create_one, product_factory};
use crate::foundry::fail;
use crate::integration::{service, with_foundry};
use crate::test_kernel::new_kernel;

const CLASS: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Integration\\AutocompleteResultsExecutorTest";

#[test]
fn testItReturnsExtraAttributes() {
    with_foundry(CLASS, |_| {
        let kernel = new_kernel(false);

        let product = Value::Object(create_one(
            product_factory(),
            php_array! { "name" => "Foo" },
        ));

        let executor = results_executor_of(&service(&kernel, "public.results_executor"))
            .expect("an AutocompleteResultsExecutor");
        let autocompleter =
            autocompleter_of(&service(&kernel, CUSTOM_ATTRIBUTES_PRODUCT_AUTOCOMPLETER))
                .expect("an autocompleter");
        let data = executor
            .fetch_results(&autocompleter, "", 1)
            .unwrap_or_else(|e| panic!("{}", fail(&e)));
        assert_eq!(data.results.len(), 1);
        let id = call(&product, "getId", &[]).expect("getId()");
        assert!(
            Value::Array(data.results[0].clone()).identical(&Value::Array(
                php_array! { "disabled" => true, "value" => id, "text" => "Foo" }
            )),
            "{:?}",
            data.results[0]
        );
    });
}
