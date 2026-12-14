//! Port of `Symfony\UX\Chartjs\DependencyInjection\ChartjsExtension`.
//!
//! The `chartjs` extension: defines the `chartjs.builder` service (and
//! its `ChartBuilderInterface` alias) and the `chartjs.twig_extension`
//! service, and prepends the package's `assets/dist` to the `AssetMapper`
//! paths when `AssetMapper` is there.
//!
//! PHP's `interface_exists(AssetMapperInterface::class)` is true: this
//! crate depends on symfony-stimulus-bundle, which depends on
//! symfony-asset-mapper.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-chartjs src/DependencyInjection/ChartjsExtension.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::extension::{
    Extension, ExtensionInterface, PrependExtensionInterface,
};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};
use symfony_finder::fs;

use crate::builder::{chart_builder, chart_builder_interface};
use crate::twig::chart_extension::EXTENSION;

/// `ChartjsExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Chartjs\\DependencyInjection\\ChartjsExtension";

/// `__DIR__.'/../../assets/dist'`: where the package's built JavaScript
/// is, beside this crate.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

/// `class ChartjsExtension extends Extension implements
/// PrependExtensionInterface`.
#[derive(Debug)]
pub struct ChartjsExtension {
    base: Extension,
}

impl Default for ChartjsExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl ChartjsExtension {
    /// `new ChartjsExtension()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
        }
    }

    /// `isAssetMapperAvailable($container)`.
    fn is_asset_mapper_available(container: &ContainerBuilder) -> Result<bool> {
        // Before Symfony 8.2, FrameworkBundle provided the AssetMapper configuration.
        let bundles_metadata = container.get_parameter("kernel.bundles_metadata")?;
        let Some(framework_bundle) = isset(&bundles_metadata, "FrameworkBundle") else {
            return Ok(false);
        };

        if isset(&bundles_metadata, "AssetMapperBundle").is_some() {
            return Ok(true);
        }
        let path = isset(&framework_bundle, "path")
            .and_then(|path| path.to_php_string())
            .unwrap_or_default();
        let file = format!(
            "{}/Resources/config/asset_mapper.php",
            path.to_string_lossy()
        );
        // is_file(), which sees the embedded vendor:// files
        Ok(fs::is_file(file.as_bytes()))
    }
}

/// `isset($value[$key])`: the entry when `value` is an array that has a
/// non-null one.
fn isset(value: &Value, key: &str) -> Option<Value> {
    value
        .as_array()
        .and_then(|array| array.get(&Key::from(key)))
        .filter(|v| !v.is_null())
        .cloned()
}

impl PrependExtensionInterface for ChartjsExtension {
    /// `prepend($container)`.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        if !Self::is_asset_mapper_available(container)? {
            return Ok(());
        }

        container.prepend_extension_config(
            "framework",
            php_array![
                "asset_mapper" => php_array![
                    "paths" => php_array![ASSETS_DIST => "@symfony/ux-chartjs"],
                ],
            ],
        );
        Ok(())
    }
}

impl ExtensionInterface for ChartjsExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, _configs: &[PhpArray], container: &mut ContainerBuilder) -> Result<()> {
        container
            .set_definition(
                "chartjs.builder",
                Definition::new(Some(chart_builder::CLASS), PhpArray::new()),
            )?
            .set_public(false);

        container
            .set_alias(chart_builder_interface::CLASS, "chartjs.builder")?
            .set_public(false);

        container
            .set_definition(
                "chartjs.twig_extension",
                Definition::new(Some(EXTENSION), PhpArray::new()),
            )?
            .add_argument(Value::from(Reference::new("stimulus.helper")))
            .add_tag("twig.extension", PhpArray::new())
            .set_public(false);
        Ok(())
    }

    /// `getAlias()`: `chartjs`, by the naming convention.
    fn get_alias(&self) -> String {
        "chartjs".to_owned()
    }

    fn prepend(&self, container: &mut ContainerBuilder) -> Option<Result<()>> {
        Some(PrependExtensionInterface::prepend(self, container))
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(self.base.get_processed_configs())
    }
}
