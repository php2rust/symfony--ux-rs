//! Upstream: symfony/ux-turbo tests/Bridge/Mercure/BroadcasterTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the hub shares the published topics (Arc<Mutex>), as the PHP closure does by reference"
)]

use std::slice;
use std::sync::{Arc, Mutex};

use mercure::jwt::static_token_provider::StaticTokenProvider;
use mercure::mock_hub::{MockHub, MockHubOptions};
use php_value::object::GenericObject;
use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_ux_turbo::bridge::mercure::broadcaster::Broadcaster;
use symfony_ux_turbo::bridge::mercure::topic_resolver::TopicResolver;
use symfony_ux_turbo::broadcaster::broadcaster_interface::BroadcasterInterface as _;
use symfony_ux_turbo::broadcaster::id_accessor::IdAccessor;

/// `new \stdClass()` with `$properties`.
fn std_class(properties: PhpArray) -> Value {
    Value::new_object(GenericObject::new("stdClass", properties))
}

/// `getBroadcastTopic($id)`.
fn broadcast_topic(id: &Value) -> String {
    let topics = Arc::new(Mutex::new(Vec::new()));
    let published = Arc::clone(&topics);
    let hub = MockHub::new(
        "http://127.0.0.1:3000/.well-known/mercure",
        Arc::new(StaticTokenProvider::new("token")),
        move |update| {
            *published.lock().unwrap() = update.topics().to_vec();
            Ok("id".to_owned())
        },
        MockHubOptions::default(),
    );

    Broadcaster::new("default", Arc::new(hub))
        .broadcast(
            &std_class(PhpArray::new()),
            "update",
            &php_array![
                "rendered_action" => "<turbo-stream></turbo-stream>",
                "id" => id.clone(),
                "private" => true,
            ],
        )
        .unwrap();

    let topics = topics.lock().unwrap();
    assert_eq!(1, topics.len());
    topics[0].clone()
}

#[rstest]
#[case::single_value(&["a-b"], "https://symfony.com/ux-turbo/stdClass/a-b")]
#[case::numbers(&["12", "34"], "https://symfony.com/ux-turbo/stdClass/12-34")]
#[case::dash_in_the_second_value(&["acme", "q3-plan"], "https://symfony.com/ux-turbo/stdClass/acme-q3%2Dplan")]
#[case::dash_in_the_first_value(&["acme-q3", "plan"], "https://symfony.com/ux-turbo/stdClass/acme%2Dq3-plan")]
#[case::reserved_characters(&["a/b", "c d"], "https://symfony.com/ux-turbo/stdClass/a%2Fb-c%20d")]
fn testTopicOfAnEntity(#[case] id: &[&str], #[case] expected_topic: &str) {
    let id = Value::Array(PhpArray::list(id.iter().map(|value| Value::from(*value))));
    let entity = std_class(php_array!["id" => id.clone()]);
    let topic_resolver = TopicResolver::new(IdAccessor::new(None));

    assert_eq!(expected_topic, broadcast_topic(&id));
    assert_eq!(
        Ok(vec![expected_topic.to_owned()]),
        topic_resolver.resolve_for_protocol_v0(slice::from_ref(&entity))
    );
    assert!(
        Value::Array(php_array![expected_topic]).identical(
            &topic_resolver
                .resolve_for_protocol_v1(&[entity])
                .unwrap()
                .to_value()
        )
    );
}
