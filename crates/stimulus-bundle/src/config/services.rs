//! Port of config/services.php: the helper, the Twig extension, the UX
//! package reader and the `AssetMapper` services.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/stimulus-bundle config/services.php

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};

/// The classes the services use.
const AUTO_IMPORT_LOCATOR: &str = "Symfony\\UX\\StimulusBundle\\AssetMapper\\AutoImportLocator";
const CONTROLLERS_MAP_GENERATOR: &str =
    "Symfony\\UX\\StimulusBundle\\AssetMapper\\ControllersMapGenerator";
const STIMULUS_LOADER_JAVA_SCRIPT_COMPILER: &str =
    "Symfony\\UX\\StimulusBundle\\AssetMapper\\StimulusLoaderJavaScriptCompiler";
const STIMULUS_HELPER: &str = "Symfony\\UX\\StimulusBundle\\Helper\\StimulusHelper";
const STIMULUS_TWIG_EXTENSION: &str = "Symfony\\UX\\StimulusBundle\\Twig\\StimulusTwigExtension";
const UX_PACKAGE_READER: &str = "Symfony\\UX\\StimulusBundle\\Ux\\UxPackageReader";
const ENVIRONMENT: &str = "Twig\\Environment";

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(Some("stimulus.helper"), Some(STIMULUS_HELPER))?
        .args(php_array![service(ENVIRONMENT).null_on_invalid()])?;

    let _ = services.alias(STIMULUS_HELPER, "stimulus.helper")?;

    services
        .set(
            Some("stimulus.twig_extension"),
            Some(STIMULUS_TWIG_EXTENSION),
        )?
        .args(php_array![service("stimulus.helper")])?
        // negative priority actually causes the stimulus_ functions from this
        // bundle to be used instead of the ones from WebpackEncoreBundle.
        .tag("twig.extension", php_array!["priority" => -10])?;

    services
        .set(
            Some("stimulus.asset_mapper.ux_package_reader"),
            Some(UX_PACKAGE_READER),
        )?
        .args(php_array![param("kernel.project_dir")])?;

    // symfony/asset-mapper services

    services
        .set(
            Some("stimulus.asset_mapper.controllers_map_generator"),
            Some(CONTROLLERS_MAP_GENERATOR),
        )?
        .args(php_array![
            service("asset_mapper"),
            service("stimulus.asset_mapper.ux_package_reader"),
            abstract_arg("controller paths"),
            abstract_arg("controllers_json_path"),
            // @legacy - only allowing null for framework-bundle 6.3
            service("stimulus.asset_mapper.auto_import_locator").null_on_invalid(),
        ])?;

    // @legacy - is removed in 6.3
    services
        .set(
            Some("stimulus.asset_mapper.auto_import_locator"),
            Some(AUTO_IMPORT_LOCATOR),
        )?
        .args(php_array![
            service("asset_mapper.importmap.config_reader"),
            service("asset_mapper"),
        ])?;

    services
        .set(
            Some("stimulus.asset_mapper.loader_javascript_compiler"),
            Some(STIMULUS_LOADER_JAVA_SCRIPT_COMPILER),
        )?
        .args(php_array![
            service("stimulus.asset_mapper.controllers_map_generator"),
            param("kernel.debug"),
        ])?
        .tag("asset_mapper.compiler", php_array!["priority" => 100])?;

    Ok(())
}
