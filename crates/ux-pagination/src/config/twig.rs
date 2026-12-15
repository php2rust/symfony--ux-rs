//! Port of config/twig.php: the renderer and the Twig extension.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination config/twig.php

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

use crate::twig::{PaginationExtension, PaginationRenderer};

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.defaults().private()?;

    services
        .set(
            Some("ux_pagination.renderer"),
            Some(PaginationRenderer::CLASS),
        )?
        .arg("$twig", service("twig"))?;

    services
        .set(
            Some("ux_pagination.twig.extension"),
            Some(PaginationExtension::CLASS),
        )?
        .arg("$renderer", service("ux_pagination.renderer"))?
        .autoconfigure(true)?
        .tag(
            "ux.twig_component.twig_renderer",
            php_array!["key" => "ux:pagination"],
        )?;

    Ok(())
}
