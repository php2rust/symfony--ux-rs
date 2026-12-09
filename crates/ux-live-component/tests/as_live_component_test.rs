//! Port of tests/Unit/Attribute/AsLiveComponentTest.php. An object and
//! its class string give the same class metadata here.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Attribute/AsLiveComponentTest.php

use php_value::reflection::{ClassInfo, MethodInfo};
use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_ux_live_component::attribute::as_live_component::AsLiveComponent;
use symfony_ux_live_component::attribute::live_listener::LiveListener;
use symfony_ux_live_component::attribute::post_hydrate::PostHydrate;
use symfony_ux_live_component::attribute::pre_dehydrate::PreDehydrate;
use symfony_ux_live_component::attribute::pre_re_render::PreReRender;
use symfony_ux_live_component::attribute::{LiveComponentClass, MethodAttribute};

use crate::fixture_components::{component_with_repeated_live_listener, component5};

const DUMMY_LIVE_COMPONENT: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Unit\\Attribute\\DummyLiveComponent";

/// `new class { #[Hook(priority: -10)] hook1, #[Hook(priority: 10)]
/// hook2, #[Hook] hook3 }`.
fn hooks_class(hook: fn(i64) -> MethodAttribute) -> LiveComponentClass {
    let info = ClassInfo::new("class@anonymous")
        .method(MethodInfo::new("hook1").returns("void"))
        .method(MethodInfo::new("hook2").returns("void"))
        .method(MethodInfo::new("hook3").returns("void"));
    LiveComponentClass::new(info)
        .with("hook1", hook(-10))
        .with("hook2", hook(10))
        .with("hook3", hook(0))
}

/// `class DummyLiveComponent` at the end of the upstream test file.
fn dummy_live_component() -> LiveComponentClass {
    let info =
        ClassInfo::new(DUMMY_LIVE_COMPONENT).method(MethodInfo::new("method").returns("bool"));
    LiveComponentClass::new(info)
        .with(
            "method",
            MethodAttribute::PreDehydrate(PreDehydrate::default()),
        )
        .with(
            "method",
            MethodAttribute::PreReRender(PreReRender::default()),
        )
        .with(
            "method",
            MethodAttribute::PostHydrate(PostHydrate::default()),
        )
        .with(
            "method",
            MethodAttribute::LiveListener(LiveListener::new("event_name")),
        )
        .with("method", MethodAttribute::LiveAction)
}

fn names(methods: &[&MethodInfo]) -> Vec<String> {
    methods.iter().map(|method| method.name.clone()).collect()
}

#[rstest]
fn testPreDehydrateMethodsAreOrderedByPriority() {
    let component =
        hooks_class(|priority| MethodAttribute::PreDehydrate(PreDehydrate::new(priority)));
    let hooks = AsLiveComponent::pre_dehydrate_methods(&component);

    assert_eq!(vec!["hook2", "hook3", "hook1"], names(&hooks));
}

#[rstest]
fn testPostHydrateMethodsAreOrderedByPriority() {
    let component =
        hooks_class(|priority| MethodAttribute::PostHydrate(PostHydrate::new(priority)));
    let hooks = AsLiveComponent::post_hydrate_methods(&component);

    assert_eq!(vec!["hook2", "hook3", "hook1"], names(&hooks));
}

#[rstest]
fn testPreMountHooksAreOrderedByPriority() {
    let component =
        hooks_class(|priority| MethodAttribute::PreReRender(PreReRender::new(priority)));
    let hooks = AsLiveComponent::pre_re_render_methods(&component);

    assert_eq!(vec!["hook2", "hook3", "hook1"], names(&hooks));
}

#[rstest]
fn testCanGetPostHydrateMethodsFromClassString() {
    let component = dummy_live_component();
    let methods = AsLiveComponent::post_hydrate_methods(&component);

    assert_eq!(1, methods.len());
    assert_eq!("method", methods[0].name);
    assert_eq!(DUMMY_LIVE_COMPONENT, methods[0].class);
}

#[rstest]
fn testCanGetLiveListeners() {
    let live_listeners = AsLiveComponent::live_listeners(&component5());

    assert_eq!(1, live_listeners.len());
    assert_eq!(
        php_array!["action" => "aListenerActionMethod", "event" => "the_event_name"],
        live_listeners[0]
    );
}

#[rstest]
fn testCanGetLiveListenersFromClassString() {
    let live_listeners = AsLiveComponent::live_listeners(&dummy_live_component());

    assert_eq!(1, live_listeners.len());
    assert_eq!(
        php_array!["action" => "method", "event" => "event_name"],
        live_listeners[0]
    );
}

#[rstest]
fn testCanGetRepeatedLiveListeners() {
    let live_listeners = AsLiveComponent::live_listeners(&component_with_repeated_live_listener());

    assert_eq!(4, live_listeners.len());
    let expected: Vec<PhpArray> = vec![
        php_array!["action" => "onBar", "event" => "bar"],
        php_array!["action" => "onFooBar", "event" => "foo"],
        php_array!["action" => "onFooBar", "event" => "bar"],
        php_array!["action" => "onFooBar", "event" => "foo:bar"],
    ];
    assert_eq!(expected, live_listeners);
}

#[rstest]
fn testCanGetRepeatedLiveListenersFromClassString() {
    let live_listeners = AsLiveComponent::live_listeners(&component_with_repeated_live_listener());

    assert_eq!(4, live_listeners.len());
}

#[rstest]
fn testCanCheckIfMethodIsAllowed() {
    let component = component5();

    assert!(AsLiveComponent::is_action_allowed(&component, "method1"));
    assert!(!AsLiveComponent::is_action_allowed(&component, "method2"));
    assert!(AsLiveComponent::is_action_allowed(
        &component,
        "aListenerActionMethod"
    ));
}
