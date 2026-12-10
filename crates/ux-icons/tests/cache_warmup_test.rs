//! tests/Integration/CacheWarmupTest.php: `cache:warmup` on a booted
//! `TestKernel` warms the local icons into the icon cache, and not the
//! icons of the Iconify sets.
//!
//! Upstream: symfony/ux-icons tests/Integration/CacheWarmupTest.php

use php_value::{Value, php_array};
use rstest::rstest;
use symfony_console::input::input::Input;
use symfony_console::output::output::BufferedOutput;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_framework_bundle::console::Application;
use symfony_ux_icons::icon::Icon;

use crate::render_icons_in_twig_test;
use crate::test_kernel::{kernel_test_case, one_at_a_time};

const CLASS: &str = "Symfony\\UX\\Icons\\Tests\\Integration\\CacheWarmupTest";

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Value {
    let Value::Object(object) = object else {
        panic!("{method}() on {}", object.debug_type());
    };
    object
        .call_method(method, arguments)
        .expect("method")
        .expect("no exception")
}

#[rstest]
fn testCacheWarmupWarmsLocalIconsOnly() {
    render_icons_in_twig_test::register();
    let _one = one_at_a_time();
    let test = kernel_test_case(CLASS);
    let pool = test
        .with_test_container(|container| {
            container.get("test.ux_icons.cache", InvalidBehavior::Exception)
        })
        .unwrap()
        .expect("pool");
    call(&pool, "clear", &[]);

    // InteractsWithConsole::executeConsoleCommand(): the booted kernel's
    // application
    let mut application = Application::new(test.kernel().expect("kernel")).unwrap();
    let mut input = Input::array(php_array!["command" => "cache:warmup"], None).unwrap();
    let mut output = BufferedOutput::new(None, false, None);
    let status = application.do_run(&mut input, &mut output).unwrap();
    assert_eq!(0, status, "{}", output.fetch());

    let has_item = |key: &str| call(&pool, "hasItem", &[Value::from(key)]).is_truthy();
    assert!(has_item(&Icon::name_to_id("user").unwrap()));
    assert!(has_item(&Icon::name_to_id("sub:check").unwrap()));

    assert!(!has_item(&Icon::name_to_id("lucide:mail").unwrap()));
    assert!(!has_item("iconify-sets"));
    test.tear_down().unwrap();
}
