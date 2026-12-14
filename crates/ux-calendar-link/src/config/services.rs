//! Port of config/services.php: the ICS builder, the providers, the
//! registry and the Twig runtime and extension.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link config/services.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, tagged_iterator,
};

use crate::ics::ics_builder::CLASS as ICS_BUILDER;
use crate::provider::google_calendar_link_provider::CLASS as GOOGLE_CALENDAR_LINK_PROVIDER;
use crate::provider::ics_calendar_link_provider::CLASS as ICS_CALENDAR_LINK_PROVIDER;
use crate::provider::office365_calendar_link_provider::CLASS as OFFICE365_CALENDAR_LINK_PROVIDER;
use crate::provider::outlook_calendar_link_provider::CLASS as OUTLOOK_CALENDAR_LINK_PROVIDER;
use crate::registry::calendar_link_provider_registry::CLASS as CALENDAR_LINK_PROVIDER_REGISTRY;
use crate::twig::ux_calendar_link_extension::CLASS as UX_CALENDAR_LINK_EXTENSION;
use crate::twig::ux_calendar_link_runtime::CLASS as UX_CALENDAR_LINK_RUNTIME;

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(Some("ux_calendar_link.ics.builder"), Some(ICS_BUILDER))?
        .arg("$clock", service("clock"))?;

    services
        .set(
            Some("ux_calendar_link.provider.google"),
            Some(GOOGLE_CALENDAR_LINK_PROVIDER),
        )?
        .tag("ux_calendar_link.provider", PhpArray::new())?;

    services
        .set(
            Some("ux_calendar_link.provider.outlook"),
            Some(OUTLOOK_CALENDAR_LINK_PROVIDER),
        )?
        .tag("ux_calendar_link.provider", PhpArray::new())?;

    services
        .set(
            Some("ux_calendar_link.provider.office365"),
            Some(OFFICE365_CALENDAR_LINK_PROVIDER),
        )?
        .tag("ux_calendar_link.provider", PhpArray::new())?;

    services
        .set(
            Some("ux_calendar_link.provider.ics"),
            Some(ICS_CALENDAR_LINK_PROVIDER),
        )?
        .args(php_array![service("ux_calendar_link.ics.builder")])?
        .tag("ux_calendar_link.provider", PhpArray::new())?;

    services
        .set(
            Some("ux_calendar_link.registry"),
            Some(CALENDAR_LINK_PROVIDER_REGISTRY),
        )?
        .args(php_array![tagged_iterator(
            "ux_calendar_link.provider",
            None,
            PhpArray::new(),
            true
        )])?;

    services.alias(CALENDAR_LINK_PROVIDER_REGISTRY, "ux_calendar_link.registry")?;

    services
        .set(
            Some("ux_calendar_link.twig.runtime"),
            Some(UX_CALENDAR_LINK_RUNTIME),
        )?
        .args(php_array![service("ux_calendar_link.registry")])?
        .tag("twig.runtime", PhpArray::new())?;

    services
        .set(
            Some("ux_calendar_link.twig.extension"),
            Some(UX_CALENDAR_LINK_EXTENSION),
        )?
        .tag("twig.extension", PhpArray::new())?;

    Ok(())
}
