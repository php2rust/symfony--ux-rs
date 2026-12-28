//! Upstream: symfony/ux-turbo tests/DependencyInjection/TurboExtensionTest.php

use php_value::{Value, php_array};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::extension::ExtensionInterface as _;
use symfony_ux_turbo::dependency_injection::turbo_extension::TurboExtension;

const IGNORE_COOKIE_DOMAIN_ERRORS: &str = ".turbo.mercure.ignore_cookie_domain_errors";

/// A container after the extension's `load($configs)`.
fn loaded(configs: &[Value]) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    TurboExtension::default()
        .load(configs, &mut container)
        .unwrap();
    container
}

#[cfg(feature = "doctrine-orm")]
#[test]
fn testBroadcastListenerIsResetBetweenRequests() {
    let container = loaded(&[Value::Array(php_array![
        "broadcast" => php_array!["doctrine_orm" => php_array!["enabled" => true]],
    ])]);

    assert!(
        Value::Array(php_array![php_array!["method" => "reset"]]).identical(&Value::Array(
            container
                .get_definition("turbo.doctrine.event_listener")
                .unwrap()
                .tag("kernel.reset")
        ))
    );
}

#[test]
fn testCookieDomainErrorsAreNotIgnoredByDefault() {
    let container = loaded(&[]);

    assert!(
        Value::Bool(false).identical(
            &container
                .get_parameter(IGNORE_COOKIE_DOMAIN_ERRORS)
                .unwrap()
        )
    );
}

#[test]
fn testCookieDomainErrorsCanBeIgnored() {
    let container = loaded(&[Value::Array(php_array![
        "mercure" => php_array!["ignore_cookie_domain_errors" => true],
    ])]);

    assert!(
        Value::Bool(true).identical(
            &container
                .get_parameter(IGNORE_COOKIE_DOMAIN_ERRORS)
                .unwrap()
        )
    );
}
