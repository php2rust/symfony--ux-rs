//! Port of config/cache.php: the `cache.ux.twig_component` pool.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-twig-component config/cache.php

use php_value::PhpArray;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    container
        .services()?
        .set(Some("cache.ux.twig_component"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;

    Ok(())
}
