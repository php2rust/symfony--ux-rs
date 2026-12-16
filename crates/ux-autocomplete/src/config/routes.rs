//! Port of `config/routes.php`: the `ux_autocomplete` route and its
//! deprecated `ux_entity_autocomplete` alias.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete config/routes.php

use php_value::Value;
use symfony_routing::loader::configurator::{AddTrait as _, RouteTrait as _};
use symfony_routing::loader::php_file_loader::PhpFile;

/// The file's path in the embedded vendor directory.
pub const ROUTES_PHP: &str = "symfony/ux-autocomplete/config/routes.php";

/// The port of `config/routes.php`.
#[must_use]
pub fn routes_php() -> PhpFile {
    PhpFile::callable(|routes| {
        routes
            .add("ux_autocomplete", Value::from("/{alias}"))?
            .controller(Value::from("ux.autocomplete.autocomplete_controller"))?;

        routes
            .alias("ux_entity_autocomplete", "ux_autocomplete")?
            .deprecate(
                "symfony/ux-autocomplete",
                "3.5",
                "The \"%alias_id%\" route alias is deprecated, use \"ux_autocomplete\" instead.",
            )?;
        Ok(())
    })
}
