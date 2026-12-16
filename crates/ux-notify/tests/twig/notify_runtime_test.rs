//! Port of tests/Twig/NotifyRuntimeTest.php.
//!
//! Upstream: symfony/ux-notify tests/Twig/NotifyRuntimeTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_twig_bridge::service::RuntimeObject;
use symfony_ux_notify::twig::notify_runtime::NotifyRuntime;

use crate::test_kernel::{Use, kernel, supports_protocol_version};

/// The hub's public URL in the kernel's configuration.
const PUBLIC_URL: &str = "http://localhost:9090/.well-known/mercure";

/// `createRuntime($mercureHub)`, then
/// `renderStreamNotifications($topics, $options)`.
fn render(mercure_hub: &str, topics: &Value, options: &PhpArray) -> String {
    let kernel = kernel(Use::Boot, mercure_hub);
    kernel.boot().unwrap();
    let service = kernel
        .get_container()
        .unwrap()
        .get("test.notify.twig_runtime", InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default();
    let runtime = RuntimeObject::of(&service)
        .expect("a runtime service")
        .runtime()
        .expect("the runtime");
    let runtime = runtime
        .downcast_ref::<NotifyRuntime>()
        .expect("assert($runtime instanceof NotifyRuntime)");
    runtime
        .render_stream_notifications(topics, options)
        .unwrap()
}

#[rstest]
#[case::two_topics(
    Value::Array(php_array!["/topic/1", "/topic/2"]),
    format!(
        "<div data-controller=\"symfony--ux-notify--notify\" data-symfony--ux-notify--notify-topics-value=\"[&quot;\\/topic\\/1&quot;,&quot;\\/topic\\/2&quot;]\" data-symfony--ux-notify--notify-hub-value=\"{PUBLIC_URL}\"></div>"
    )
)]
#[case::one_topic(
    Value::from("/topic/1"),
    format!(
        "<div data-controller=\"symfony--ux-notify--notify\" data-symfony--ux-notify--notify-topics-value=\"[&quot;\\/topic\\/1&quot;]\" data-symfony--ux-notify--notify-hub-value=\"{PUBLIC_URL}\"></div>"
    )
)]
#[case::default_topic(
    Value::Array(PhpArray::new()),
    format!(
        "<div data-controller=\"symfony--ux-notify--notify\" data-symfony--ux-notify--notify-topics-value=\"[&quot;https:\\/\\/symfony.com\\/notifier&quot;]\" data-symfony--ux-notify--notify-hub-value=\"{PUBLIC_URL}\"></div>"
    )
)]
fn testStreamNotifications(#[case] topics: Value, #[case] expected: String) {
    assert_eq!(
        expected,
        render("mercure.hub.default", &topics, &PhpArray::new())
    );
}

#[test]
fn testStreamNotificationsFromProtocolV1Hub() {
    // The recorded install has symfony/mercure-bundle 0.6.1: PHP runs the test.
    assert!(supports_protocol_version());

    let rendered = render("mercure.hub.v1", &Value::from("/topic/1"), &PhpArray::new());

    assert_eq!(
        "<div data-controller=\"symfony--ux-notify--notify\" data-symfony--ux-notify--notify-topics-value=\"[&quot;\\/topic\\/1&quot;]\" data-symfony--ux-notify--notify-hub-value=\"http://localhost:9090/.well-known/mercure\" data-symfony--ux-notify--notify-protocol-version-value=\"1.0\"></div>",
        rendered
    );
}
