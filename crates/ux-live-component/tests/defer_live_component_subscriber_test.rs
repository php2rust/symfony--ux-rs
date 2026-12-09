//! Port of tests/Unit/EventListener/DeferLiveComponentSubscriberTest.php.
//! Upstream passes the `ComponentMetadata` as the mounted component's
//! object; the subscriber does not read it, so here it is a `stdClass`.
//!
//! Upstream: symfony/ux-live-component tests/Unit/EventListener/DeferLiveComponentSubscriberTest.php

use php_value::object::StdClass;
use php_value::value::new_object;
use php_value::{Key, PhpArray, PhpString, Value, php_array};
use rstest::rstest;
use symfony_ux_live_component::event_listener::defer_live_component_subscriber::DeferLiveComponentSubscriber;
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::event::post_mount_event::PostMountEvent;
use symfony_ux_twig_component::event::pre_render_event::PreRenderEvent;
use symfony_ux_twig_component::mounted_component::{
    ComponentAttributesHandle, MountedComponent, MountedComponentHandle,
};
use twig::runtime::escaper::EscaperRuntime;

fn create_post_mount_event(data: PhpArray) -> PostMountEvent {
    let component_metadata = ComponentMetadata::new(php_array!["live" => true]);
    let mut event = PostMountEvent::new(
        new_object(StdClass::default()),
        data.clone(),
        Some(component_metadata),
        PhpArray::new(),
    );
    event.set_data(data);
    event
}

fn has(array: &PhpArray, key: &str) -> bool {
    array.contains_key(&Key::from(key))
}

/// `new MountedComponent('test_component', ..., new ComponentAttributes([],
/// $escaper), [], $extraMetadata)`.
fn mounted_component(extra_metadata: PhpArray) -> MountedComponentHandle {
    MountedComponentHandle::new(MountedComponent::new(
        "test_component",
        new_object(StdClass::default()),
        ComponentAttributesHandle::new(ComponentAttributes::new(
            PhpArray::new(),
            EscaperRuntime::new(b"UTF-8"),
        )),
        Some(PhpArray::new()),
        extra_metadata,
    ))
}

#[rstest]
fn testLoadingAttributeIsExtracted() {
    let subscriber = DeferLiveComponentSubscriber::new();
    let mut event = create_post_mount_event(php_array!["loading" => "lazy"]);

    subscriber.on_post_mount(&mut event).unwrap();

    assert!(has(event.extra_metadata(), "loading"));
    assert_eq!(
        Some(&Value::from("lazy")),
        event.extra_metadata().get(&Key::from("loading"))
    );
    assert!(!has(event.data(), "loading"));
}

#[rstest]
fn testLoadingAttributeIsNotExtractedWhenComponentIsNotLive() {
    let data = php_array!["loading" => "lazy"];
    let mut event = PostMountEvent::new(
        new_object(StdClass::default()),
        data.clone(),
        Some(ComponentMetadata::new(PhpArray::new())),
        PhpArray::new(),
    );
    event.set_data(data);

    let subscriber = DeferLiveComponentSubscriber::new();
    subscriber.on_post_mount(&mut event).unwrap();

    assert!(!has(event.extra_metadata(), "loading"));
    assert!(has(event.data(), "loading"));
}

#[rstest]
fn testLoadingAttributesAreRemoved() {
    let subscriber = DeferLiveComponentSubscriber::new();
    let mut event = create_post_mount_event(php_array![
        "loading" => Value::Null,
        "loading-template" => Value::Null,
        "loading-tag" => Value::Null,
    ]);

    subscriber.on_post_mount(&mut event).unwrap();

    assert!(!has(event.data(), "loading"));
    assert!(!has(event.data(), "loading-template"));
    assert!(!has(event.data(), "loading-tag"));
}

#[rstest]
#[case::foo(Value::from("foo"))]
#[case::true_(Value::Bool(true))]
#[case::array(Value::Array(php_array!["foo"]))]
#[case::false_string(Value::from("false"))]
fn testInvalidLoadingValuesThrows(#[case] value: Value) {
    let subscriber = DeferLiveComponentSubscriber::new();
    let mut event = create_post_mount_event(php_array!["loading" => value]);

    let error = subscriber.on_post_mount(&mut event).unwrap_err();

    assert_eq!("InvalidArgumentException", error.class);
}

#[rstest]
fn testOnPreRenderUsesEventTemplateInsteadOfMetadataTemplate() {
    let subscriber = DeferLiveComponentSubscriber::new();

    let metadata =
        ComponentMetadata::new(php_array!["template" => "original_metadata_template.html.twig"]);

    let mounted = mounted_component(php_array!["loading" => "lazy"]);

    let mut event =
        PreRenderEvent::new(mounted, metadata, php_array!["existing_var" => "value"]).unwrap();

    event.set_template(
        PhpString::from("dynamically_changed_template.html.twig"),
        None,
    );

    subscriber.on_pre_render(&mut event).unwrap();

    assert_eq!(
        &PhpString::from("@LiveComponent/deferred.html.twig"),
        event.template()
    );

    let variables = event.variables();
    assert!(has(variables, "componentTemplate"));
    assert_eq!(
        Some(&Value::from("dynamically_changed_template.html.twig")),
        variables.get(&Key::from("componentTemplate"))
    );

    assert_eq!(
        Some(&Value::from("lazy")),
        variables.get(&Key::from("loading"))
    );
    assert_eq!(
        Some(&Value::from("value")),
        variables.get(&Key::from("existing_var"))
    );
}

#[rstest]
fn testOnPreRenderDoesNothingWhenNoLoadingMetadata() {
    let subscriber = DeferLiveComponentSubscriber::new();

    let metadata = ComponentMetadata::new(php_array!["template" => "original_template.html.twig"]);

    let mounted = mounted_component(PhpArray::new());

    let mut event = PreRenderEvent::new(mounted, metadata, PhpArray::new()).unwrap();

    subscriber.on_pre_render(&mut event).unwrap();

    assert_eq!(
        &PhpString::from("original_template.html.twig"),
        event.template()
    );
}
