//! Port of config/debug.php: the listener that serves the configurations
//! in debug.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native config/debug.php

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

use crate::event_listener::dev_server_event_listener::CLASS as DEV_SERVER_EVENT_LISTENER;

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(
            Some(".ux_native.listener.dev_server_listener"),
            Some(DEV_SERVER_EVENT_LISTENER),
        )?
        .args(php_array![service(".ux_native.configuration_builder")])?
        .tag(
            "kernel.event_listener",
            php_array!["event" => "kernel.request", "method" => "onKernelRequest", "priority" => 33],
        )?;
    Ok(())
}
