//! Port of config/services.php: the native listener, the Twig extension,
//! the navigator, the controller of the historical locations, the
//! configuration builder and the build command.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native config/services.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

use crate::command::build_configurations_command::CLASS as BUILD_CONFIGURATIONS_COMMAND;
use crate::configuration_builder::CLASS as CONFIGURATION_BUILDER;
use crate::controller::historical_location_controller::CLASS as HISTORICAL_LOCATION_CONTROLLER;
use crate::event_listener::native_listener::CLASS as NATIVE_LISTENER;
use crate::navigation::native_navigator::CLASS as NATIVE_NAVIGATOR;
use crate::twig::native_extension::CLASS as NATIVE_EXTENSION;

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    container
        .services()?
        .set(
            Some(".ux_native.listener.native_listener"),
            Some(NATIVE_LISTENER),
        )?
        .tag(
            "kernel.event_listener",
            php_array!["event" => "kernel.request", "method" => "onKernelRequest"],
        )?;

    container
        .services()?
        .set(
            Some("ux_native.twig.native_extension"),
            Some(NATIVE_EXTENSION),
        )?
        .args(php_array![service("request_stack")])?
        .tag("twig.extension", PhpArray::new())?;

    services
        .set(Some("ux_native.navigator"), Some(NATIVE_NAVIGATOR))?
        .args(php_array![service("request_stack"), service("router")])?;
    services.alias(NATIVE_NAVIGATOR, "ux_native.navigator")?;

    services
        .set(
            Some("ux_native.controller.historical_location"),
            Some(HISTORICAL_LOCATION_CONTROLLER),
        )?
        .public()?;

    services
        .set(
            Some(".ux_native.configuration_builder"),
            Some(CONFIGURATION_BUILDER),
        )?
        .args(php_array!["%ux_native.output_dir%"])?;
    services
        .set(
            Some(".ux_native.command.build_configurations"),
            Some(BUILD_CONFIGURATIONS_COMMAND),
        )?
        .args(php_array![service(".ux_native.configuration_builder")])?
        .tag("console.command", PhpArray::new())?;
    Ok(())
}
