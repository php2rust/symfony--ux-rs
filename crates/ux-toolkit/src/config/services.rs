//! Port of config/services.php: the commands, the registries, the kit
//! factory and synchronizers, the kit context runner and the component
//! documentation parser.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-toolkit config/services.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, inline_service, param, service, service_locator,
};

use crate::command::{create_kit_command, debug_kit_command, install_command};
use crate::dependency_injection::service_objects::{
    COMPONENT_DOC_PARSER, GIT_HUB_REGISTRY, INSTALLATION_DIRECTORIES, KIT_CONTEXT_RUNNER,
    KIT_FACTORY, KIT_SYNCHRONIZER, LOCAL_REGISTRY, RECIPE_SYNCHRONIZER, REGISTRY_FACTORY,
};
use crate::registry::Type;

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    // Commands

    services
        .set(
            Some(".ux_toolkit.command.debug_kit"),
            Some(debug_kit_command::CLASS),
        )?
        .args(php_array![service(".ux_toolkit.kit.kit_factory")])?
        .tag("console.command", PhpArray::new())?;

    services
        .set(
            Some(".ux_toolkit.command.create_kit"),
            Some(create_kit_command::CLASS),
        )?
        .args(php_array![service("filesystem")])?
        .tag("console.command", PhpArray::new())?;

    services
        .set(
            Some(".ux_toolkit.command.install"),
            Some(install_command::CLASS),
        )?
        .args(php_array![
            service(".ux_toolkit.registry.registry_factory"),
            service("filesystem"),
            inline_service(Some(INSTALLATION_DIRECTORIES)).args(php_array![
                param(".ux_toolkit.components.dir"),
                param(".ux_toolkit.components.subdirectory"),
                param(".ux_toolkit.controllers.dir"),
                param(".ux_toolkit.controllers.subdirectory"),
            ])?,
        ])?
        .tag("console.command", PhpArray::new())?;

    // Registry

    services
        .set(
            Some(".ux_toolkit.registry.registry_factory"),
            Some(REGISTRY_FACTORY),
        )?
        .args(php_array![service_locator(php_array![
            Type::Local.value() => service(".ux_toolkit.registry.local"),
            Type::GitHub.value() => service(".ux_toolkit.registry.github"),
        ])?])?;

    services
        .set(Some(".ux_toolkit.registry.local"), Some(LOCAL_REGISTRY))?
        .args(php_array![
            service(".ux_toolkit.kit.kit_factory"),
            service("filesystem"),
        ])?;

    services
        .set(Some(".ux_toolkit.registry.github"), Some(GIT_HUB_REGISTRY))?
        .args(php_array![
            service(".ux_toolkit.kit.kit_factory"),
            service("filesystem"),
            service("http_client").null_on_invalid(),
        ])?;

    // Kit

    services
        .set(Some(".ux_toolkit.kit.kit_factory"), Some(KIT_FACTORY))?
        .args(php_array![
            service("filesystem"),
            service(".ux_toolkit.kit.kit_synchronizer"),
        ])?;

    services
        .set(
            Some(".ux_toolkit.kit.kit_synchronizer"),
            Some(KIT_SYNCHRONIZER),
        )?
        .args(php_array![
            service("filesystem"),
            service(".ux_toolkit.recipe.recipe_synchronizer"),
        ])?;

    services
        .set(
            Some("ux_toolkit.kit.kit_context_runner"),
            Some(KIT_CONTEXT_RUNNER),
        )?
        .public()?
        .args(php_array![
            service("twig"),
            service("ux.twig_component.component_factory"),
        ])?;

    services.set(
        Some(".ux_toolkit.recipe.recipe_synchronizer"),
        Some(RECIPE_SYNCHRONIZER),
    )?;

    // Component

    services
        .set(
            Some("ux_toolkit.component.component_doc_parser"),
            Some(COMPONENT_DOC_PARSER),
        )?
        .public()?
        .args(php_array![service("twig")])?;

    Ok(())
}
