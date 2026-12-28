//! `AutocompleteResultsExecutorTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Integration/AutocompleteResultsExecutorTest.php

use std::sync::Arc;

use php_value::{Value, php_array};
use php2rust_doctrine_dbal::DriverManager;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::{
    EntityManagerInterface, entity_manager_of, object_manager_of,
};
use php2rust_doctrine_orm::object::construct;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_orm::tools::SchemaTool;
use symfony_doctrine_bridge::form::values::ObjectManagerObject;
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_framework_bundle::test::kernel_test_case::KernelTestCase;
use symfony_property_access::dependency_injection::PropertyAccessorObject;
use symfony_ux_autocomplete::autocompleter_interface::{
    Autocompleter, EntityAutocompleterInterface,
};
use symfony_ux_autocomplete::dependency_injection::service_objects::{
    autocompleter_of, entity_metadata_factory_of, entity_search_util_of, results_executor_of,
};
use symfony_ux_autocomplete::form::wrapped_entity_type_autocompleter::WrappedEntityTypeAutocompleter;

use crate::fixtures::CUSTOM_ATTRIBUTES_PRODUCT_AUTOCOMPLETER;
use crate::fixtures::entity::{CATEGORY, call};
use crate::fixtures::factory::{category_factory, create_one, product_factory};
use crate::fixtures::form::CATEGORY_NO_CHOICE_LABEL_AUTOCOMPLETE_TYPE;
use crate::foundry::fail;
use crate::integration::{service, test_service, with_foundry};
use crate::test_kernel::{Hooks, new_kernel};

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

/// A new entity manager over an SQLite database in memory, with the
/// configuration of `$doctrine->getManager()` and the table of the
/// categories.
fn other_entity_manager(case: &KernelTestCase<Hooks>) -> Arc<dyn EntityManagerInterface> {
    let configuration = ManagerRegistryObject::of(&test_service(case, "doctrine"))
        .expect("a ManagerRegistry")
        .get_manager(None)
        .ok()
        .and_then(entity_manager_of)
        .expect("an entity manager")
        .get_configuration()
        .clone();
    let connection = DriverManager::get_connection(
        php_array! { "driver" => "pdo_sqlite", "memory" => true },
        None,
    )
    .expect("a connection");
    let entity_manager: Arc<dyn EntityManagerInterface> =
        EntityManager::create(Arc::new(connection), configuration, None)
            .unwrap_or_else(|e| panic!("{}", fail(&e)));
    let metadata = entity_manager
        .get_class_metadata(CATEGORY)
        .unwrap_or_else(|e| panic!("{}", fail(&e)));
    run_now(SchemaTool::new(&entity_manager).create_schema(&[metadata]))
        .unwrap_or_else(|e| panic!("{}", fail(&e)));
    entity_manager
}

#[test]
fn testItQueriesTheEntityManagerOfTheField() {
    with_foundry(CLASS, |case| {
        create_one(
            category_factory(),
            php_array! { "name" => "default category" },
        );

        let entity_manager = other_entity_manager(case);
        let category = construct(CATEGORY, &[]).expect("new Category()");
        let value = Value::Object(category.clone());
        call(&value, "setName", &[Value::from("other category")]).expect("setName()");
        call(&value, "setCode", &[Value::from("other")]).expect("setCode()");
        entity_manager
            .persist(&category)
            .unwrap_or_else(|e| panic!("{}", fail(&e)));
        run_now(entity_manager.flush()).unwrap_or_else(|e| panic!("{}", fail(&e)));

        let autocompleter = WrappedEntityTypeAutocompleter::new(
            CATEGORY_NO_CHOICE_LABEL_AUTOCOMPLETE_TYPE,
            form_factory_of(&test_service(case, "form.factory")).expect("a form factory"),
            entity_metadata_factory_of(&test_service(
                case,
                "ux.autocomplete.entity_metadata_factory",
            ))
            .expect("an EntityMetadataFactory"),
            PropertyAccessorObject::of(&test_service(case, "property_accessor"))
                .expect("a property accessor"),
            entity_search_util_of(&test_service(case, "ux.autocomplete.entity_search_util"))
                .expect("an EntitySearchUtil"),
        );
        autocompleter
            .set_options(php_array! {
                "em" => ObjectManagerObject::value(&object_manager_of(entity_manager)),
            })
            .expect("an options aware autocompleter")
            .unwrap_or_else(|e| panic!("{}", fail(&e)));

        let results = results_executor_of(&test_service(case, "public.results_executor"))
            .expect("an AutocompleteResultsExecutor")
            .fetch_results(&Autocompleter::Entity(Arc::new(autocompleter)), "", 1)
            .unwrap_or_else(|e| panic!("{}", fail(&e)));
        let texts: Vec<_> = results
            .results
            .iter()
            .map(|result| result.get(&"text".into()).cloned())
            .collect();
        assert_eq!(vec![Some(Value::from("other category"))], texts);
    });
}
