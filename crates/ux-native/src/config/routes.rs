//! Port of config/routes.php: the routes of the historical locations.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native config/routes.php

use symfony_config::Error as ConfigError;
use symfony_routing::loader::configurator::{AddTrait as _, RouteTrait as _, RoutingConfigurator};

/// `return static function (RoutingConfigurator $routes): void { ... };`.
pub(super) fn configure(routes: &RoutingConfigurator) -> Result<(), ConfigError> {
    for location in ["recede", "refresh", "resume"] {
        routes
            .add(
                &format!("ux_native_{location}_historical_location"),
                format!("/{location}_historical_location"),
            )?
            .controller(format!(
                "ux_native.controller.historical_location::{location}"
            ))?
            .methods(&["GET"])?;
    }
    Ok(())
}
