//! Port of tests/Unit/Util/LiveAttributesCollectionTest.php.
//!
//! The upstream test boots the kernel only to pass `twig` to a class that
//! takes no constructor argument; the collection is built without it.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Util/LiveAttributesCollectionTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_ux_live_component::util::live_attributes_collection::LiveAttributesCollection;

#[rstest]
fn testToArray() {
    let mut collection = LiveAttributesCollection::new();
    // call all setter methods on $collection to create a great test case
    // pass descriptive values to each setter method
    collection.set_live_controller("my-component");
    collection.set_live_id("the-live-id");
    collection.set_fingerprint("the-fingerprint");
    collection.set_props(php_array!["the" => "props"]);
    collection.set_url("the-live-url");
    collection.set_listeners(php_array!["event_name" => "theActionName"]);
    collection.set_events_to_emit(PhpArray::list([
        Value::Array(php_array![
            "event" => "event_name1",
            "data" => php_array!["the" => "data"],
            "target" => "up",
            "componentName" => "the-component",
        ]),
        Value::Array(php_array![
            "event" => "event_name2",
            "data" => php_array!["the" => "data"],
            "target" => Value::Null,
            "componentName" => Value::Null,
        ]),
    ]));
    collection.set_query_url_mapping(php_array![
        "foo" => php_array!["name" => "foo"],
        "bar" => php_array!["name" => "bar"],
    ]);

    let expected = php_array![
        "data-controller" => "live",
        "data-live-name-value" => "my-component",
        "id" => "the-live-id",
        "data-live-fingerprint-value" => "the-fingerprint",
        "data-live-props-value" => r#"{"the":"props"}"#,
        "data-live-url-value" => "the-live-url",
        "data-live-listeners-value" => r#"{"event_name":"theActionName"}"#,
        "data-live-events-to-emit-value" => r#"[{"event":"event_name1","data":{"the":"data"},"target":"up","componentName":"the-component"},{"event":"event_name2","data":{"the":"data"},"target":null,"componentName":null}]"#,
        "data-live-query-mapping-value" => r#"{"foo":{"name":"foo"},"bar":{"name":"bar"}}"#,
    ];

    assert_eq!(expected, collection.to_array().unwrap());
}
