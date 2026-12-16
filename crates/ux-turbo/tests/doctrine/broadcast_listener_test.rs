//! Port of tests/Doctrine/BroadcastListenerTest.php.
//!
//! Upstream: symfony/ux-turbo tests/Doctrine/BroadcastListenerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the listener and the broadcaster are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use php2rust_doctrine_event_manager::EventListenerRegistry as _;
use php2rust_doctrine_orm::events;
use symfony_ux_turbo::broadcaster::doctrine_ids::SharedEntityManager;
use symfony_ux_turbo::doctrine::broadcast_listener::BroadcastListener;

use super::orm_support::{
    CollectingBroadcaster, MEMBERSHIP, assign, create, membership, now, player, team,
};

/// `listenTo($entityManager)`.
fn listen_to(entity_manager: &SharedEntityManager) -> Arc<CollectingBroadcaster> {
    let broadcaster = Arc::new(CollectingBroadcaster::default());
    let listener = Arc::new(BroadcastListener::new(broadcaster.clone()));
    entity_manager.with_event_manager(|evm| {
        evm.add_event_listener(&[events::ON_FLUSH, events::POST_FLUSH], listener);
    });
    broadcaster
}

/// `[[$action, ['id' => ['player' => '1', 'team' => '2']]]]`.
fn expected(action: &str) -> Vec<(String, PhpArray)> {
    vec![(
        action.to_owned(),
        php_array!["id" => php_array!["player" => "1", "team" => "2"]],
    )]
}

/// Whether the broadcasts are `===` the expected ones.
fn same(expected: &[(String, PhpArray)], actual: &[(String, PhpArray)]) -> bool {
    expected.len() == actual.len()
        && expected.iter().zip(actual).all(|(e, a)| {
            e.0 == a.0 && Value::Array(e.1.clone()).identical(&Value::Array(a.1.clone()))
        })
}

#[test]
fn testBroadcastACreatedEntityWhoseIdentifierIsMadeOfAssociations() {
    let entity_manager = create();
    let broadcaster = listen_to(&entity_manager);

    let player = player(1);
    let team = team(2);
    entity_manager.persist(&player).unwrap();
    entity_manager.persist(&team).unwrap();
    entity_manager.persist(&membership(&player, &team)).unwrap();
    now(entity_manager.flush()).unwrap();

    let broadcasts = broadcaster.broadcasts();
    assert!(same(&expected("create"), &broadcasts), "{broadcasts:?}");
}

#[test]
fn testBroadcastAnUpdatedEntityWhoseIdentifierIsMadeOfAssociations() {
    let entity_manager = create();

    let player = player(1);
    let team = team(2);
    entity_manager.persist(&player).unwrap();
    entity_manager.persist(&team).unwrap();
    entity_manager.persist(&membership(&player, &team)).unwrap();
    now(entity_manager.flush()).unwrap();
    entity_manager.clear().unwrap();

    // Reloading makes the identifier associations lazy, a state the create path never reaches.
    let membership = now(entity_manager.find(
        MEMBERSHIP,
        Value::Array(php_array!["player" => 1, "team" => 2]),
    ))
    .unwrap()
    .expect("the membership");

    let broadcaster = listen_to(&entity_manager);

    assign(&membership, "role", Value::from("captain"));
    now(entity_manager.flush()).unwrap();

    let broadcasts = broadcaster.broadcasts();
    assert!(same(&expected("update"), &broadcasts), "{broadcasts:?}");
}
