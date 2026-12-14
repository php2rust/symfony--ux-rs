//! Port of `config/twig_component.php`: the `UX:Map` Twig component.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map config/twig_component.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names the PHP file as scripts/sources.sh reads it"
)]

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;

use crate::twig::ux_map_component::CLASS as UX_MAP_COMPONENT;

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    container
        .services()?
        .set(Some(".ux_map.twig_component.map"), Some(UX_MAP_COMPONENT))?
        .tag("twig.component", php_array!["key" => "UX:Map"])?;
    Ok(())
}
