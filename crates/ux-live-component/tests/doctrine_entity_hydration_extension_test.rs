//! Port of tests/Integration/Hydration/DoctrineEntityHydrationExtensionTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Integration/Hydration/DoctrineEntityHydrationExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel test case is shared as Rc and the extension as Arc, as PHP shares them"
)]

use std::rc::Rc;
use std::sync::Arc;

use foundry::factory::{Attributes, Factory};
use php_value::value::same_object;
use php_value::{Key, Value};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_framework_bundle::test::kernel_test_case::KernelTestCase;
use symfony_framework_bundle::test::test_container::TestContainer;
use symfony_ux_live_component::dependency_injection::hydration_extensions::HydrationExtensionObject;
use symfony_ux_live_component::hydration::HydrationExtensionInterface;

use crate::foundry::{FoundryTest, composite_id_entity_factory, foreign_key_id_entity_factory};
use crate::test_kernel::{Hooks, kernel_test_case, one_at_a_time};

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Integration\\Hydration\\DoctrineEntityHydrationExtensionTest";
const COMPOSITE_ID: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\CompositeIdEntity";
const FOREIGN_KEY_ID: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\ForeignKeyIdEntity";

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
