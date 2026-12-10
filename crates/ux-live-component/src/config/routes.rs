//! Port of config/routes.php: the `ux_live_component` route.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component config/routes.php

use php_value::php_array;
use symfony_config::Error as ConfigError;
use symfony_routing::loader::configurator::{AddTrait, RouteTrait, RoutingConfigurator};

/// `return function (RoutingConfigurator $routes) { ... };`.
pub(super) fn configure(routes: &RoutingConfigurator) -> Result<(), ConfigError> {
    routes
        .add("ux_live_component", "/{_live_component}/{_live_action}")?
        .defaults(&php_array!["_live_action" => "get"])?;
    Ok(())
}
