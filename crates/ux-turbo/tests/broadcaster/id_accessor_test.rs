//! Port of tests/Broadcaster/IdAccessorTest.php.
//!
//! Upstream: symfony/ux-turbo tests/Broadcaster/IdAccessorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the Doctrine registry is shared (Arc), as the container shares it"
)]

use std::sync::Arc;

use php_value::{Value, php_array};
use symfony_ux_turbo::broadcaster::doctrine_ids::{ManagerRegistry, SharedEntityManager};
use symfony_ux_turbo::broadcaster::id_accessor::IdAccessor;
use symfony_ux_turbo::error::Result;

use crate::doctrine::orm_support::{create, membership, player, team};

/// `$this->createStub(ManagerRegistry::class)` whose
/// `getManagerForClass()` returns `EntityManagerFactory::create()`.
struct ManagerRegistryStub(SharedEntityManager);

impl ManagerRegistry for ManagerRegistryStub {
    fn get_manager_for_class(&self, _class: &str) -> Result<Option<SharedEntityManager>> {
        Ok(Some(Arc::clone(&self.0)))
    }
}

/// `createIdAccessor()`.
fn create_id_accessor() -> IdAccessor {
    IdAccessor::with_doctrine(None, Some(Arc::new(ManagerRegistryStub(create()))))
}

#[test]
fn testGetEntityIdReturnsTheIdentifierValue() {
    let id = create_id_accessor()
        .get_entity_id(&Value::Object(player(42)))
        .unwrap()
        .expect("an identifier");

    assert!(Value::Array(php_array!["id" => 42]).identical(&Value::Array(id)));
}

#[test]
fn testGetEntityIdResolvesAnAssociationToItsOwnIdentifier() {
    let membership = membership(&player(1), &team(2));

    let id = create_id_accessor()
        .get_entity_id(&Value::Object(membership))
        .unwrap()
        .expect("an identifier");

    assert!(Value::Array(php_array!["player" => "1", "team" => "2"]).identical(&Value::Array(id)));
}
