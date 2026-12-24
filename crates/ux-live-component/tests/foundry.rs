//! zenstruck/foundry in the tests: the `Factories` and `ResetDatabase`
//! traits ([`FoundryTest`]), the fixture factories of
//! tests/Fixtures/Factory, and the methods of the fixture entities that
//! the factories and the tests call.
//!
//! Upstream: symfony/ux-live-component tests/Fixtures/Factory/CategoryFixtureEntityFactory.php tests/Fixtures/Factory/CompositeIdEntityFactory.php tests/Fixtures/Factory/ForeignKeyIdEntityFactory.php tests/Fixtures/Factory/ProductFixtureEntityFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "factory definitions are shared by the factories' clones (Arc)"
)]

use std::ops::Deref;
use std::rc::Rc;
use std::sync::{Arc, Once};

use foundry::factory::{
    Attributes, FACTORY, Factory, FactoryDefinition, FactoryKind, OBJECT_FACTORY,
    PERSISTENT_OBJECT_FACTORY,
};
use foundry::lazy_value::lazy;
use foundry::object::instantiator::{Parameter, register_constructor};
use foundry::services::ServiceObject;
use foundry::test::factories::{boot_foundry, shutdown_foundry};
use foundry::test::reset_database::{
    reset_database_before_each_test, reset_database_before_first_test,
};
use php_value::{Object, PhpArray, Thrown, Value, php_array};
use php2rust_doctrine_orm::object::{
    EntityObject, construct, method, register_method, void_method,
};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::Error as DiError;
use symfony_framework_bundle::test::kernel_test_case::{KernelTestCase, KernelTestCaseHooks};
use symfony_framework_bundle::test::test_container::TestContainer;

use crate::test_kernel::{Hooks, kernel_test_case};

/// `Zenstruck\Foundry\Configuration`'s service.
const CONFIGURATION: &str = ".zenstruck_foundry.configuration";

/// `Entity1::class`.
pub const ENTITY1: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\Entity1";
pub const CATEGORY: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\CategoryFixtureEntity";
/// `User::class`.
pub const USER: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\User";
/// `ProductFixtureEntity::class`.
pub const PRODUCT: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\ProductFixtureEntity";
const COMPOSITE_ID: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\CompositeIdEntity";
const FOREIGN_KEY_ID: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\ForeignKeyIdEntity";

/// A thrown error as a test failure.
fn fail(e: &Thrown) -> String {
    format!("{}: {}", e.class, e.message.to_string_lossy())
}

/// `getContainer()->get('.zenstruck_foundry.configuration')`, `None`
/// when the container has no such service.
fn configuration_service<H>(case: &KernelTestCase<H>) -> Result<Option<Value>, Thrown>
where
    H: KernelTestCaseHooks,
{
    let to_thrown = |e: DiError| Thrown::new(e.class(), e.message(), e.code());
    let container = case.get_container().map_err(to_thrown)?;
    let container = TestContainer::from_value(&container)
        .ok_or_else(|| Thrown::new("TypeError", "test.service_container", 0))?;
    if !container.has(CONFIGURATION).map_err(to_thrown)? {
        return Ok(None);
    }
    container
        .get(CONFIGURATION, InvalidBehavior::Exception)
        .map_err(to_thrown)
}

/// A test case that uses `Factories` and `ResetDatabase`: the database
/// is reset (`#[BeforeClass]` and `#[Before]`) when it is made, Foundry
/// is booted for the test case's container, and dropping it shuts
/// Foundry down (`#[After]`).
pub struct FoundryTest;

impl FoundryTest {
    /// The hooks of the test class `class`, for the test case `case`
    /// (its container gives Foundry's configuration). The caller holds
    /// [`one_at_a_time`](crate::test_kernel::one_at_a_time).
    pub fn new<T>(class: &'static str, case: &Rc<T>) -> Self
    where
        T: Deref<Target = KernelTestCase<Hooks>> + 'static,
    {
        Self::reset_database(class);
        let case = Rc::clone(case);
        boot_foundry(move || configuration_service(&case));
        Self
    }

    /// The hooks of the test class `class`, for a `KernelTestCase`.
    pub fn kernel(class: &'static str, case: &Rc<KernelTestCase<Hooks>>) -> Self {
        Self::reset_database(class);
        let case = Rc::clone(case);
        boot_foundry(move || configuration_service(&case));
        Self
    }

    /// `ResetDatabase`: before the first test and before each test.
    fn reset_database(class: &'static str) {
        declare_entity_methods();
        let case = kernel_test_case(class);
        reset_database_before_first_test(
            || configuration_service(&case),
            || {
                case.ensure_kernel_shutdown()
                    .expect("ensureKernelShutdown()");
            },
        )
        .unwrap_or_else(|e| panic!("{}", fail(&e)));
        let case = kernel_test_case(class);
        reset_database_before_each_test(
            || configuration_service(&case),
            || {
                case.ensure_kernel_shutdown()
                    .expect("ensureKernelShutdown()");
            },
        )
        .unwrap_or_else(|e| panic!("{}", fail(&e)));
    }
}

impl Drop for FoundryTest {
    fn drop(&mut self) {
        shutdown_foundry();
    }
}

/// A fixture factory: its class and the class of its objects.
struct FixtureFactory {
    factory_class: &'static str,
    class: &'static str,
    defaults: fn() -> Result<PhpArray, Thrown>,
}

impl FactoryDefinition for FixtureFactory {
    fn factory_class(&self) -> &str {
        self.factory_class
    }

    fn kind(&self) -> FactoryKind {
        FactoryKind::PersistentObject
    }

    fn class(&self) -> &str {
        self.class
    }

    fn defaults(&self) -> Result<Attributes, Thrown> {
        (self.defaults)().map(Attributes::Array)
    }
}

/// `self::faker()->name()`.
fn faker_name() -> Result<PhpArray, Thrown> {
    let name = Factory::faker()?.name(None);
    Ok(php_array! { "name" => name })
}

/// `CategoryFixtureEntityFactory`.
pub fn category_fixture_entity_factory() -> Arc<dyn FactoryDefinition> {
    Arc::new(FixtureFactory {
        factory_class: "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Factory\\CategoryFixtureEntityFactory",
        class: CATEGORY,
        defaults: faker_name,
    })
}

/// `ProductFixtureEntityFactory`.
pub fn product_fixture_entity_factory() -> Arc<dyn FactoryDefinition> {
    Arc::new(FixtureFactory {
        factory_class: "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Factory\\ProductFixtureEntityFactory",
        class: PRODUCT,
        defaults: faker_name,
    })
}

/// `rand(1, \PHP_INT_MAX)`: PHP's generator is seeded at random, as
/// `RandomState` is.
fn rand_id() -> Value {
    use std::hash::{BuildHasher, RandomState};
    let random = RandomState::new().hash_one(0_u8) >> 1;
    Value::Int(i64::try_from(random).unwrap_or(i64::MAX).max(1))
}

/// `CompositeIdEntityFactory`.
pub fn composite_id_entity_factory() -> Arc<dyn FactoryDefinition> {
    Arc::new(FixtureFactory {
        factory_class: "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Factory\\CompositeIdEntityFactory",
        class: COMPOSITE_ID,
        defaults: || Ok(php_array! { "firstIdPart" => rand_id(), "secondIdPart" => rand_id() }),
    })
}

/// `ForeignKeyIdEntityFactory`.
pub fn foreign_key_id_entity_factory() -> Arc<dyn FactoryDefinition> {
    Arc::new(FixtureFactory {
        factory_class: "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Factory\\ForeignKeyIdEntityFactory",
        class: FOREIGN_KEY_ID,
        defaults: || {
            Ok(php_array! {
                "id" => lazy(|| construct(ENTITY1, &[]).map(Value::Object)),
            })
        },
    })
}

/// The Rust constructors of the factories, which are services of the
/// kernel: Foundry's factory registry gives them to `Factory::new()`.
pub fn register_classes(registry: &mut ClassRegistry) {
    for factory in [
        category_fixture_entity_factory(),
        composite_id_entity_factory(),
        foreign_key_id_entity_factory(),
        product_fixture_entity_factory(),
    ] {
        let class = factory.factory_class().to_owned();
        let metadata = registry
            .class(&class)
            .map_or_else(|| ClassMetadata::class(&class), |c| (*c).clone())
            .with_constructor(move |_| {
                Ok(ServiceObject::value(
                    factory.factory_class(),
                    &[FACTORY, OBJECT_FACTORY, PERSISTENT_OBJECT_FACTORY],
                    Arc::clone(&factory),
                ))
            });
        registry.add_class(metadata);
    }
}

/// `$this->$name = $value` in a method of an entity.
fn set(this: &Object, name: &str, value: Value) -> Result<(), Thrown> {
    let entity = this
        .downcast_ref::<EntityObject>()
        .ok_or_else(|| Thrown::new("Error", "not an entity", 0))?;
    entity.assign(name, value).map(drop)
}

/// `$this->$name`.
fn get(this: &Object, name: &str) -> Result<Value, Thrown> {
    let entity = this
        .downcast_ref::<EntityObject>()
        .ok_or_else(|| Thrown::new("Error", "not an entity", 0))?;
    Ok(entity.read(name)?.unwrap_or_default())
}

/// The bodies of the fixture entities' methods and constructors (the
/// recorded classes declare the methods, not what they do).
pub fn declare_entity_methods() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // CompositeIdEntity::__construct(private int $firstIdPart, private int $secondIdPart)
        register_constructor(
            COMPOSITE_ID,
            vec![
                Parameter::required("firstIdPart"),
                Parameter::required("secondIdPart"),
            ],
        );
        register_method(
            COMPOSITE_ID,
            "__construct",
            void_method(|this, call| {
                set(this, "firstIdPart", call.argument(0))?;
                set(this, "secondIdPart", call.argument(1))
            }),
        );

        // ForeignKeyIdEntity::__construct(public Entity1 $id)
        register_constructor(FOREIGN_KEY_ID, vec![Parameter::required("id")]);
        register_method(
            FOREIGN_KEY_ID,
            "__construct",
            void_method(|this, call| set(this, "id", call.argument(0))),
        );

        // CategoryFixtureEntity::getId(), getName(), setName(string $name)
        register_method(CATEGORY, "getId", method(|this, _call| get(this, "id")));
        register_method(CATEGORY, "getName", method(|this, _call| get(this, "name")));
        register_method(
            CATEGORY,
            "setName",
            void_method(|this, call| set(this, "name", call.argument(0))),
        );

        // User: the UserInterface methods
        register_method(
            USER,
            "getRoles",
            method(|_this, _call| Ok(Value::Array(PhpArray::list([Value::from("ROLE_USER")])))),
        );
        register_method(USER, "eraseCredentials", void_method(|_this, _call| Ok(())));
        register_method(
            USER,
            "getUsername",
            method(|this, _call| get(this, "username")),
        );
        register_method(
            USER,
            "getUserIdentifier",
            method(|this, _call| get(this, "username")),
        );
        register_method(USER, "getPassword", method(|_this, _call| Ok(Value::Null)));
        register_method(USER, "getSalt", method(|_this, _call| Ok(Value::Null)));
    });
}
