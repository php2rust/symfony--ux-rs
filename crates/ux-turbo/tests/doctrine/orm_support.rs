//! The Doctrine ORM side of the Doctrine tests: `EntityManagerFactory`
//! (an entity manager on a new in-memory `pdo_sqlite` database with the
//! schema of the fixture entities), the constructors of the fixture
//! entities, and `CollectingBroadcaster`.
//!
//! The entities are declared from `tests/data/orm_classes.json`, which
//! `oracle/recorders/turbo_orm_classes.php` records through PHP's
//! reflection, with their `#[Broadcast]` attributes; the recorded classes
//! declare the methods, not what they do.
//!
//! Upstream: symfony/ux-turbo tests/Fixtures/EntityManagerFactory.php tests/Fixtures/CollectingBroadcaster.php
//! Upstream: symfony/ux-turbo tests/Fixtures/Entity/Membership.php tests/Fixtures/Entity/Player.php tests/Fixtures/Entity/Team.php

#![expect(
    clippy::disallowed_types,
    reason = "the entity manager and the broadcaster are shared (Arc), as PHP shares objects"
)]

use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, Mutex, Once, PoisonError};
use std::task::{Context, Poll, Waker};

use php_value::{Key, Object, PhpArray, Thrown, Value};
use php2rust_doctrine_dbal::DriverManager;
use php2rust_doctrine_orm::configuration::Configuration;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::mapping::driver::AttributeDriver;
use php2rust_doctrine_orm::object::{EntityObject, construct, method, register_method};
use php2rust_doctrine_orm::tools::SchemaTool;
use serde_json::Value as Json;
use symfony_doctrine_bridge::test::recorded_classes;
use symfony_ux_turbo::attribute::broadcast::{Broadcast, declare_class_attributes};
use symfony_ux_turbo::broadcaster::broadcaster_interface::BroadcasterInterface;
use symfony_ux_turbo::broadcaster::doctrine_ids::SharedEntityManager;
use symfony_ux_turbo::error::Result;

/// The recorded entity classes.
const CLASSES: &str = include_str!("../data/orm_classes.json");

/// `Membership::class`.
pub const MEMBERSHIP: &str = "Symfony\\UX\\Turbo\\Tests\\Fixtures\\Entity\\Membership";
/// `Player::class`.
pub const PLAYER: &str = "Symfony\\UX\\Turbo\\Tests\\Fixtures\\Entity\\Player";
/// `Team::class`.
pub const TEAM: &str = "Symfony\\UX\\Turbo\\Tests\\Fixtures\\Entity\\Team";

/// The entities of `tests/Fixtures/Entity`.
const ENTITIES: [&str; 3] = [MEMBERSHIP, PLAYER, TEAM];

/// The value of a future that is ready at once (`pdo_sqlite` does not
/// suspend).
pub fn now<T>(future: impl Future<Output = T>) -> T {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("pdo_sqlite suspended a call"),
    }
}

/// `EntityManagerFactory::create()`: the attribute driver of
/// `tests/Fixtures/Entity` with native lazy objects, and the schema of
/// all its entities.
pub fn create() -> SharedEntityManager {
    declare_entities();
    let mut params = PhpArray::new();
    params.insert(Key::from("driver"), Value::from("pdo_sqlite"));
    params.insert(Key::from("memory"), Value::Bool(true));
    let connection = Arc::new(DriverManager::get_connection(params, None).unwrap());

    let configuration = Configuration::new();
    configuration.set_metadata_driver_impl(Arc::new(
        AttributeDriver::new(Vec::<String>::new(), true).unwrap(),
    ));
    configuration.enable_native_lazy_objects(true).unwrap();
    let em: SharedEntityManager = EntityManager::create(connection, configuration, None).unwrap();

    // getAllMetadata(): the entities of the directory.
    let metadata = ENTITIES
        .iter()
        .map(|class| em.get_class_metadata(class).unwrap())
        .collect::<Vec<_>>();
    now(SchemaTool::new(&em).create_schema(&metadata)).unwrap();
    em
}

/// `$this->$name = $value`.
fn set(this: &Object, name: &str, value: Value) -> Result<(), Thrown> {
    let entity = this
        .downcast_ref::<EntityObject>()
        .ok_or_else(|| Thrown::new("Error", "not an entity", 0))?;
    entity.assign(name, value).map(drop)
}

/// `$entity->$name = $value`, in a test.
pub fn assign(entity: &Object, name: &str, value: Value) {
    set(entity, name, value).unwrap();
}

/// `new Player($id)`.
pub fn player(id: i64) -> Object {
    declare_entities();
    construct(PLAYER, &[Value::Int(id)]).unwrap()
}

/// `new Team($id)`.
pub fn team(id: i64) -> Object {
    declare_entities();
    construct(TEAM, &[Value::Int(id)]).unwrap()
}

/// `new Membership($player, $team)`.
pub fn membership(player: &Object, team: &Object) -> Object {
    declare_entities();
    construct(
        MEMBERSHIP,
        &[Value::Object(player.clone()), Value::Object(team.clone())],
    )
    .unwrap()
}

/// A JSON value of the recorder, as PHP's `json_decode($json, true)`.
fn php(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map_or_else(|| Value::Float(n.as_f64().unwrap()), Value::Int),
        Json::String(s) => Value::from(s.as_str()),
        Json::Array(list) => Value::Array(PhpArray::list(list.iter().map(php))),
        Json::Object(map) => {
            let mut array = PhpArray::new();
            for (key, value) in map {
                array.insert(Key::from(key.as_str()), php(value));
            }
            Value::Array(array)
        }
    }
}

/// The fixture entities (classes, constructors and `#[Broadcast]`
/// attributes), once.
pub fn declare_entities() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        recorded_classes::declare(CLASSES).unwrap();
        let json: Json = serde_json::from_str(CLASSES).unwrap();
        for (class, attributes) in json["broadcast"].as_object().unwrap() {
            let attributes = attributes
                .as_array()
                .unwrap()
                .iter()
                .map(|options| match php(options) {
                    Value::Array(options) => Broadcast::new(options),
                    other => panic!("options: {other:?}"),
                })
                .collect();
            declare_class_attributes(class, attributes);
        }
        // public function __construct(public int $id)
        for class in [PLAYER, TEAM] {
            register_method(
                class,
                "__construct",
                method(|this, call| {
                    set(this, "id", call.argument(0))?;
                    Ok(Value::Null)
                }),
            );
        }
        // public function __construct(public Player $player, public Team $team, public string $role = 'member')
        register_method(
            MEMBERSHIP,
            "__construct",
            method(|this, call| {
                set(this, "player", call.argument(0))?;
                set(this, "team", call.argument(1))?;
                let role = call
                    .arguments
                    .get(2)
                    .cloned()
                    .unwrap_or_else(|| Value::from("member"));
                set(this, "role", role)?;
                Ok(Value::Null)
            }),
        );
    });
}

/// `CollectingBroadcaster`: the `[$action, $options]` of each broadcast.
#[derive(Debug, Default)]
pub struct CollectingBroadcaster {
    /// `$broadcasts`.
    pub broadcasts: Mutex<Vec<(String, PhpArray)>>,
}

impl CollectingBroadcaster {
    /// `$broadcaster->broadcasts`.
    #[expect(
        clippy::disallowed_methods,
        reason = "test code: a poisoned lock is a failed test already"
    )]
    pub fn broadcasts(&self) -> Vec<(String, PhpArray)> {
        self.broadcasts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl BroadcasterInterface for CollectingBroadcaster {
    #[expect(
        clippy::disallowed_methods,
        reason = "test code: a poisoned lock is a failed test already"
    )]
    fn broadcast(&self, _entity: &Value, action: &str, options: &PhpArray) -> Result<()> {
        self.broadcasts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((action.to_owned(), options.clone()));
        Ok(())
    }
}
