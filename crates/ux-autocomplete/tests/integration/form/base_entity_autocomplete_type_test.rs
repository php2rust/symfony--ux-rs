//! `BaseEntityAutocompleteTypeTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Integration/Form/BaseEntityAutocompleteTypeTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use php2rust_doctrine_orm::entity_manager_interface::{EntityManagerInterface, entity_manager_of};
use php2rust_doctrine_orm::entity_repository::EntityRepository;
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use php2rust_doctrine_orm::run_now::run_now;
use symfony_doctrine_bridge::form::values::{EntityRepositoryObject, QueryBuilderObject};
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_form::callable::Callable;
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::form_interface::FormRef;
use symfony_framework_bundle::test::kernel_test_case::KernelTestCase;

use crate::fixtures::entity::{CATEGORY, call};
use crate::fixtures::factory::{category_factory, create_one};
use crate::fixtures::{
    CATEGORY_WITH_CALLBACK_AS_CUSTOM_VALUE, CATEGORY_WITH_PROPERTY_NAME_AS_CUSTOM_VALUE,
};
use crate::foundry::fail;
use crate::integration::{test_service, with_foundry};
use crate::test_kernel::Hooks;

const CLASS: &str =
    "Symfony\\UX\\Autocomplete\\Tests\\Integration\\Form\\BaseEntityAutocompleteTypeTest";

/// `self::getContainer()->get(EntityManagerInterface::class)`.
fn entity_manager(case: &KernelTestCase<Hooks>) -> Arc<dyn EntityManagerInterface> {
    ManagerRegistryObject::of(&test_service(case, "doctrine"))
        .expect("a ManagerRegistry")
        .get_manager(None)
        .ok()
        .and_then(entity_manager_of)
        .expect("an entity manager")
}

/// Runs `test` after `createCategories()`.
fn with_categories(test: impl FnOnce(&KernelTestCase<Hooks>)) {
    with_foundry(CLASS, |case| {
        for i in 1..=10 {
            create_one(
                category_factory(),
                php_array! { "name" => format!("foo{i}"), "code" => format!("code{i}") },
            );
        }
        entity_manager(case).clear().expect("clear()");
        test(case);
    });
}

/// `createForm($type, $options, $data)`.
fn create_form(
    case: &KernelTestCase<Hooks>,
    type_: &str,
    mut options: PhpArray,
    data: Value,
) -> FormRef {
    options.insert("csrf_protection", Value::Bool(false));
    form_factory_of(&test_service(case, "form.factory"))
        .expect("a form factory")
        .create_named("category", type_, data, options)
        .unwrap_or_else(|e| panic!("{e:?}"))
}

/// `countLoadedCategories()`.
fn count_loaded_categories(case: &KernelTestCase<Hooks>) -> usize {
    entity_manager(case)
        .get_unit_of_work()
        .get_identity_map()
        .iter()
        .filter(|(class, _)| class == CATEGORY)
        .map(|(_, entities)| entities.len())
        .sum()
}

/// `$category->getCode()`.
fn code(category: &Value) -> String {
    call(category, "getCode", &[])
        .expect("getCode()")
        .to_php_string()
        .expect("a string")
        .to_string_lossy()
        .into_owned()
}

/// `static fn (EntityRepository $repository) => $change($repository->createQueryBuilder('c'))`.
fn query_builder(change: fn(&mut QueryBuilder)) -> Value {
    Callable::new(move |arguments| {
        let make = arguments
            .first()
            .and_then(Value::as_object)
            .and_then(|object| object.downcast_ref::<EntityRepositoryObject>())
            .expect("a repository")
            .create_query_builder("c");
        Ok(QueryBuilderObject::value(Arc::new(move || {
            let mut query_builder = make()?;
            change(&mut query_builder);
            Ok(query_builder)
        })))
    })
    .to_value()
}

#[test]
fn testSubmitLoadsOnlyTheEntityOfThePropertyPathChoiceValue() {
    with_categories(|case| {
        let form = create_form(
            case,
            CATEGORY_WITH_PROPERTY_NAME_AS_CUSTOM_VALUE,
            PhpArray::new(),
            Value::Null,
        );

        form.submit(Value::from("code3"), true).expect("submit()");

        assert!(form.is_synchronized());
        assert_eq!("code3", code(&form.get_data().expect("getData()")));
        assert_eq!(1, count_loaded_categories(case));
    });
}

#[test]
fn testSubmitOfMultipleValuesLoadsOnlyTheirEntities() {
    with_categories(|case| {
        let form = create_form(
            case,
            CATEGORY_WITH_PROPERTY_NAME_AS_CUSTOM_VALUE,
            php_array! { "multiple" => true },
            Value::Null,
        );

        let submitted = PhpArray::list([Value::from("code5"), Value::from("code3")]);
        form.submit(Value::Array(submitted), true)
            .expect("submit()");

        assert!(form.is_synchronized());
        let codes: Vec<String> = match form.get_data().expect("getData()") {
            Value::Object(collection) => collection
                .traverse()
                .expect("a traversable")
                .expect("the entities")
                .iter()
                .map(|(_, category)| code(category))
                .collect(),
            other => panic!("a collection: {other:?}"),
        };
        assert_eq!(vec!["code5", "code3"], codes);
        assert_eq!(2, count_loaded_categories(case));
    });
}

#[test]
fn testSubmitOfAnUnknownValueLoadsNoEntity() {
    with_categories(|case| {
        let form = create_form(
            case,
            CATEGORY_WITH_PROPERTY_NAME_AS_CUSTOM_VALUE,
            PhpArray::new(),
            Value::Null,
        );

        form.submit(Value::from("unknown"), true).expect("submit()");

        assert!(!form.is_synchronized());
        assert_eq!(0, count_loaded_categories(case));
    });
}

#[test]
fn testSubmitKeepsTheConditionsOfTheQueryBuilder() {
    with_categories(|case| {
        let query_builder = query_builder(|query_builder| {
            query_builder
                .and_where(vec![Value::from("c.code <> :code")])
                .expect("andWhere()")
                .set_parameter("code", "code3", None);
        });
        let form = create_form(
            case,
            CATEGORY_WITH_PROPERTY_NAME_AS_CUSTOM_VALUE,
            php_array! { "query_builder" => query_builder },
            Value::Null,
        );

        form.submit(Value::from("code3"), true).expect("submit()");

        assert!(!form.is_synchronized());
    });
}

#[test]
fn testSubmitWithALimitInTheQueryBuilder() {
    with_categories(|case| {
        let query_builder = query_builder(|query_builder| {
            query_builder
                .order_by("c.id", None)
                .and_then(|query_builder| query_builder.set_max_results(Some(5)))
                .expect("setMaxResults()");
        });
        let form = create_form(
            case,
            CATEGORY_WITH_PROPERTY_NAME_AS_CUSTOM_VALUE,
            php_array! { "query_builder" => query_builder },
            Value::Null,
        );

        form.submit(Value::from("code3"), true).expect("submit()");

        assert!(form.is_synchronized());
        assert_eq!("code3", code(&form.get_data().expect("getData()")));
    });
}

#[test]
fn testRenderingLoadsOnlyTheEntityOfTheData() {
    with_categories(|case| {
        let repository: Arc<EntityRepository> = entity_manager(case)
            .get_repository(CATEGORY)
            .unwrap_or_else(|e| panic!("{}", fail(&e)));
        let category =
            run_now(repository.find_by(&php_array! { "code" => "code3" }, None, Some(1), None))
                .unwrap_or_else(|e| panic!("{}", fail(&e)))
                .remove(0);
        let form = create_form(
            case,
            CATEGORY_WITH_PROPERTY_NAME_AS_CUSTOM_VALUE,
            PhpArray::new(),
            Value::Object(category),
        );

        let view = form.create_view(None).expect("createView()");

        assert_eq!(Value::from("code3"), view.var("value"));
        assert_eq!(1, count_loaded_categories(case));
    });
}

#[test]
fn testSubmitWithACallableChoiceValue() {
    with_categories(|case| {
        let form = create_form(
            case,
            CATEGORY_WITH_CALLBACK_AS_CUSTOM_VALUE,
            PhpArray::new(),
            Value::Null,
        );

        form.submit(Value::from("code3"), true).expect("submit()");

        assert!(form.is_synchronized());
        assert_eq!("code3", code(&form.get_data().expect("getData()")));
    });
}
