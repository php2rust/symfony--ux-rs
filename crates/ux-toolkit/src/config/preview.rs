//! Port of config/preview.php: the kit registry, the assets generator,
//! the cache warmer and the importmap config reader of the kit preview.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-toolkit config/preview.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};

use crate::dependency_injection::service_objects::{
    PREVIEW_ASSETS_CACHE_WARMER, PREVIEW_ASSETS_GENERATOR, PREVIEW_IMPORT_ALIAS_COMPILER,
    PREVIEW_IMPORT_MAP_CONFIG_READER, PREVIEW_KIT_REGISTRY,
};

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(
            Some(".ux_toolkit.preview.kit_registry"),
            Some(PREVIEW_KIT_REGISTRY),
        )?
        .args(php_array![
            service(".ux_toolkit.kit.kit_factory"),
            abstract_arg("kit dirs, set by PreviewPass"),
        ])?;

    services
        .set(
            Some(".ux_toolkit.preview.assets_generator"),
            Some(PREVIEW_ASSETS_GENERATOR),
        )?
        .args(php_array![
            service("asset_mapper.importmap.remote_package_storage"),
            service("filesystem"),
            service("asset_mapper.importmap.config_reader"),
            param(".ux_toolkit.preview.importmap_aliases"),
        ])?;

    services
        .set(
            Some(".ux_toolkit.preview.cache_warmer"),
            Some(PREVIEW_ASSETS_CACHE_WARMER),
        )?
        .args(php_array![
            service(".ux_toolkit.preview.kit_registry"),
            service(".ux_toolkit.preview.assets_generator"),
            service("filesystem"),
            abstract_arg("output dir, set by PreviewPass"),
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?;

    services
        .set(
            Some(".ux_toolkit.preview.importmap_config_reader"),
            Some(PREVIEW_IMPORT_MAP_CONFIG_READER),
        )?
        .decorate(
            Some("asset_mapper.importmap.config_reader"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service(".inner"),
            abstract_arg("entrypoints, set by PreviewPass"),
            abstract_arg("importmap.php path, set by PreviewPass"),
            service("asset_mapper.importmap.remote_package_storage"),
        ])?;

    services
        .set(
            Some(".ux_toolkit.preview.import_alias_compiler"),
            Some(PREVIEW_IMPORT_ALIAS_COMPILER),
        )?
        .args(php_array![param(".ux_toolkit.preview.importmap_aliases")])?
        // Before the JavaScriptImportPathCompiler, which resolves the imports it rewrites
        .tag("asset_mapper.compiler", php_array!["priority" => 10])?;

    Ok(())
}
