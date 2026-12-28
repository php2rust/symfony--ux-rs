//! Port of tests/Integration/Hydration/DoctrineEntityHydrationExtensionTest.php
//! and tests/Unit/Hydration/DoctrineEntityHydrationExtensionTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Integration/Hydration/DoctrineEntityHydrationExtensionTest.php tests/Unit/Hydration/DoctrineEntityHydrationExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel test case is shared as Rc and the extension as Arc, as PHP shares them"
)]

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use foundry::factory::{Attributes, Factory};
use php_value::value::same_object;
use php_value::{Key, Object, Thrown, Value, php_array};
use php2rust_doctrine_orm::entity_manager_interface::object_manager_of;
use php2rust_doctrine_orm::object::{EntityObject, construct};
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_persistence::ObjectManager;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_framework_bundle::test::kernel_test_case::KernelTestCase;
use symfony_framework_bundle::test::test_container::TestContainer;
use symfony_uid::value::UidValue;
use symfony_ux_live_component::dependency_injection::hydration_extensions::HydrationExtensionObject;
use symfony_ux_live_component::exception::is_hydration_exception;
use symfony_ux_live_component::hydration::HydrationExtensionInterface;
use symfony_ux_live_component::hydration::doctrine_entity_hydration_extension::{
    DoctrineEntityHydrationExtension, ManagerForClass,
};

use crate::foundry::{
    ENTITY1, FoundryTest, UUID_ID, composite_id_entity_factory, entity_manager,
    foreign_key_id_entity_factory, uuid_id_entity_factory,
};
use crate::test_kernel::{Hooks, kernel_test_case, one_at_a_time};

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Integration\\Hydration\\DoctrineEntityHydrationExtensionTest";
const COMPOSITE_ID: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\CompositeIdEntity";
const FOREIGN_KEY_ID: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\ForeignKeyIdEntity";

const ALIASED: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\AliasedEntity";
const ALIASED_INTERFACE: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\AliasedEntityInterface";

/// `$object->$name`.
fn prop(object: &Object, name: &str) -> Value {
    object
        .properties()
        .get(&Key::from(name))
        .cloned()
        .unwrap_or_default()
}

/// `self::getContainer()->get('ux.live_component.doctrine_entity_hydration_extension')`.
fn extension(case: &KernelTestCase<Hooks>) -> Arc<dyn HydrationExtensionInterface + Send + Sync> {
    let container = case.get_container().expect("container");
    let container = TestContainer::from_value(&container).expect("test container");
    let service = container
        .get(
            "ux.live_component.doctrine_entity_hydration_extension",
            InvalidBehavior::Exception,
        )
        .expect("service")
        .expect("service");
    HydrationExtensionObject::of(&service).expect("a hydration extension")
}

#[test]
fn testCompositeId() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(CLASS));
    let _foundry = FoundryTest::kernel(CLASS, &case);

    let composite_id_entity = Factory::new(composite_id_entity_factory(), Attributes::default())
        .and_then(|factory| factory.create_object(Attributes::default()))
        .expect("createOne()");

    let extension = extension(&case);

    let hydrated = extension
        .hydrate(
            &extension
                .dehydrate(&composite_id_entity)
                .expect("dehydrate()"),
            COMPOSITE_ID,
        )
        .expect("hydrate()")
        .expect("an entity");
    assert!(same_object(&composite_id_entity, &hydrated));

    case.tear_down().expect("tearDown()");
}

#[test]
fn testForeignKeyId() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(CLASS));
    let _foundry = FoundryTest::kernel(CLASS, &case);

    let foreign_key_id_entity =
        Factory::new(foreign_key_id_entity_factory(), Attributes::default())
            .and_then(|factory| factory.create_object(Attributes::default()))
            .expect("createOne()");

    let extension = extension(&case);

    let dehydrated = extension
        .dehydrate(&foreign_key_id_entity)
        .expect("dehydrate()");

    // $foreignKeyIdEntity->id->id
    let Some(Value::Object(id)) = foreign_key_id_entity
        .properties()
        .get(&Key::from("id"))
        .cloned()
    else {
        panic!("no id entity");
    };
    let id_id = id
        .properties()
        .get(&Key::from("id"))
        .cloned()
        .unwrap_or_default();
    assert!(id_id.identical(&dehydrated), "{id_id:?} !== {dehydrated:?}");

    let hydrated = extension
        .hydrate(&dehydrated, FOREIGN_KEY_ID)
        .expect("hydrate()")
        .expect("an entity");
    assert!(same_object(&foreign_key_id_entity, &hydrated));

    case.tear_down().expect("tearDown()");
}

#[test]
fn testListOfIdentifiersIsRejected() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(CLASS));
    let _foundry = FoundryTest::kernel(CLASS, &case);
    let em = entity_manager(&case);
    let entity1 = construct(ENTITY1, &[]).unwrap();
    let entity2 = construct(ENTITY1, &[]).unwrap();
    em.persist(&entity1).unwrap();
    em.persist(&entity2).unwrap();
    run_now(em.flush()).unwrap();
    em.clear().unwrap();

    let extension = extension(&case);

    let ids = php_array![prop(&entity1, "id"), prop(&entity2, "id")];
    let error = extension
        .hydrate(&Value::Array(php_array! { "id" => ids }), ENTITY1)
        .expect_err("A list of identifiers should be rejected.");
    assert!(is_hydration_exception(&error), "{error:?}");
    assert_eq!(
        format!("Invalid identifier sent for entity \"{ENTITY1}\"."),
        error.message.to_string_lossy()
    );

    assert_eq!(0, em.get_unit_of_work().size());

    case.tear_down().expect("tearDown()");
}

#[test]
fn testListOfIdentifiersIsRejectedForCompositeId() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(CLASS));
    let _foundry = FoundryTest::kernel(CLASS, &case);

    let attributes = php_array! { "firstIdPart" => 1, "secondIdPart" => 2 };
    Factory::new(composite_id_entity_factory(), Attributes::default())
        .and_then(|factory| factory.create_object(Attributes::from(attributes)))
        .expect("createOne()");

    let extension = extension(&case);

    let data = php_array! { "firstIdPart" => 1, "secondIdPart" => php_array![1, 2] };
    let error = extension
        .hydrate(&Value::Array(data), COMPOSITE_ID)
        .expect_err("a list as a part of the identifier");
    assert!(is_hydration_exception(&error), "{error:?}");

    case.tear_down().expect("tearDown()");
}

#[test]
fn testSupportsInterfaceResolvedToEntity() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(CLASS));
    let _foundry = FoundryTest::kernel(CLASS, &case);
    let extension = extension(&case);

    assert!(extension.supports(ALIASED_INTERFACE));
    assert!(extension.supports(ALIASED));
    assert!(!extension.supports("Countable"));

    case.tear_down().expect("tearDown()");
}

#[test]
fn testHydrateInterfaceResolvedToEntity() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(CLASS));
    let _foundry = FoundryTest::kernel(CLASS, &case);
    let extension = extension(&case);
    let em = entity_manager(&case);

    let entity = construct(ALIASED, &[]).unwrap();
    entity
        .downcast_ref::<EntityObject>()
        .expect("an entity")
        .assign("name", Value::from("foo"))
        .unwrap();
    em.persist(&entity).unwrap();
    run_now(em.flush()).unwrap();

    let dehydrated = extension.dehydrate(&entity).unwrap();

    assert!(prop(&entity, "id").identical(&dehydrated), "{dehydrated:?}");
    let hydrated = extension.hydrate(&dehydrated, ALIASED_INTERFACE).unwrap();
    assert!(same_object(&entity, &hydrated.expect("an entity")));
    let none = extension.hydrate(&Value::Null, ALIASED_INTERFACE).unwrap();
    assert!(none.is_none());

    case.tear_down().expect("tearDown()");
}

#[test]
fn testHydrateNewEntityTypedWithResolvedInterface() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(CLASS));
    let _foundry = FoundryTest::kernel(CLASS, &case);
    let extension = extension(&case);

    let dehydrated = extension
        .dehydrate(&construct(ALIASED, &[]).unwrap())
        .unwrap();
    let hydrated = extension.hydrate(&dehydrated, ALIASED_INTERFACE).unwrap();

    assert_eq!(Value::Array(php_array![]), dehydrated);
    assert!(hydrated.expect("an entity").instance_of(ALIASED));

    case.tear_down().expect("tearDown()");
}

#[test]
fn testUuidId() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(CLASS));
    let _foundry = FoundryTest::kernel(CLASS, &case);

    let uuid_id_entity = Factory::new(uuid_id_entity_factory(), Attributes::default())
        .and_then(|factory| factory.create_object(Attributes::default()))
        .expect("createOne()");

    let extension = extension(&case);

    let dehydrated = extension.dehydrate(&uuid_id_entity).unwrap();

    let id = UidValue::of(&prop(&uuid_id_entity, "id")).expect("a Uuid");
    assert_eq!(Value::from(id.as_abstract().to_rfc4122()), dehydrated);
    let hydrated = extension.hydrate(&dehydrated, UUID_ID).unwrap();
    assert!(same_object(&uuid_id_entity, &hydrated.expect("an entity")));

    case.tear_down().expect("tearDown()");
}

/// tests/Unit/Hydration/DoctrineEntityHydrationExtensionTest.php: the
/// registry mock, which counts `getManagerForClass()`.
struct Registry {
    manager: Option<Arc<dyn ObjectManager>>,
    calls: AtomicUsize,
}

impl ManagerForClass for Registry {
    fn get_manager_for_class(
        &self,
        _class: &str,
    ) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.manager.clone())
    }

    fn get_managers(&self) -> Result<Vec<Arc<dyn ObjectManager>>, Thrown> {
        Ok(self.manager.iter().cloned().collect())
    }
}

/// The mock and `new DoctrineEntityHydrationExtension([$registry])`.
fn counting(
    manager: Option<Arc<dyn ObjectManager>>,
) -> (Arc<Registry>, DoctrineEntityHydrationExtension) {
    let registry = Arc::new(Registry {
        manager,
        calls: AtomicUsize::new(0),
    });
    let registries = Arc::clone(&registry);
    let extension = DoctrineEntityHydrationExtension::new(Box::new(move || {
        Ok(vec![Arc::clone(&registries) as Arc<dyn ManagerForClass>])
    }));
    (registry, extension)
}

/// The mock gives the kernel's entity manager.
#[test]
fn testItLooksUpTheManagerOfAClassOnce() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(CLASS));
    let _foundry = FoundryTest::kernel(CLASS, &case);
    let entity = construct(ENTITY1, &[]).unwrap();
    entity
        .downcast_ref::<EntityObject>()
        .expect("an entity")
        .assign("id", Value::Int(42))
        .unwrap();

    let (registry, extension) = counting(Some(object_manager_of(entity_manager(&case))));

    assert!(extension.supports(ENTITY1));
    assert_eq!(Value::Int(42), extension.dehydrate(&entity).unwrap());
    assert_eq!(Value::Int(42), extension.dehydrate(&entity).unwrap());
    assert_eq!(1, registry.calls.load(Ordering::SeqCst));

    case.tear_down().expect("tearDown()");
}

#[test]
fn testItLooksUpAClassWithoutManagerOnce() {
    let (registry, extension) = counting(None);

    assert!(!extension.supports("stdClass"));
    assert!(!extension.supports("stdClass"));
    assert_eq!(1, registry.calls.load(Ordering::SeqCst));
}
