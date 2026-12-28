//! Port of config/services.php: the cache warmer, the dumper, the route
//! normalizer and printer, and the warm-cache command.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-router config/services.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};

use crate::cache_warmer::dump_directory_cache_warmer::CLASS as DUMP_DIRECTORY_CACHE_WARMER;
use crate::cache_warmer::routes_cache_warmer::CLASS as ROUTES_CACHE_WARMER;
use crate::command::warm_cache_command::CLASS as WARM_CACHE_COMMAND;
use crate::route_normalizer::CLASS as ROUTE_NORMALIZER;
use crate::routes_dumper::CLASS as ROUTES_DUMPER;
use crate::type_script_route_printer::CLASS as TYPE_SCRIPT_ROUTE_PRINTER;

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(
            Some("ux.router.cache_warmer.routes_cache_warmer"),
            Some(ROUTES_CACHE_WARMER),
        )?
        .args(php_array![
            service("router"),
            service("ux.router.routes_dumper"),
            abstract_arg("dump_directory"),
            abstract_arg("dump_typescript"),
            abstract_arg("routes_patterns"),
            param("kernel.default_locale"),
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?;

    services
        .set(
            Some("ux.router.cache_warmer.dump_directory_cache_warmer"),
            Some(DUMP_DIRECTORY_CACHE_WARMER),
        )?
        .args(php_array![
            service("filesystem"),
            abstract_arg("dump_directory"),
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?;

    services
        .set(Some("ux.router.routes_dumper"), Some(ROUTES_DUMPER))?
        .args(php_array![
            service("ux.router.route_normalizer"),
            service("ux.router.typescript_route_printer"),
            service("filesystem"),
        ])?;

    services.set(Some("ux.router.route_normalizer"), Some(ROUTE_NORMALIZER))?;

    services.set(
        Some("ux.router.typescript_route_printer"),
        Some(TYPE_SCRIPT_ROUTE_PRINTER),
    )?;

    services
        .set(
            Some(".ux_router.command.warm_cache"),
            Some(WARM_CACHE_COMMAND),
        )?
        .args(php_array![
            service("ux.router.cache_warmer.routes_cache_warmer"),
            param("kernel.cache_dir"),
        ])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
