//! Port of `config/twig_component.php`: the `UX:Icon` component.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons config/twig_component.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names the PHP file as scripts/sources.sh reads it"
)]

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;

/// `UXIconComponent::class`.
const UX_ICON_COMPONENT: &str = "Symfony\\UX\\Icons\\Twig\\UXIconComponent";

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    container
        .services()?
        .set(
            Some(".ux_icons.twig_component.icon"),
            Some(UX_ICON_COMPONENT),
        )?
        .tag("twig.component", php_array!["key" => "UX:Icon"])?;

    Ok(())
}
