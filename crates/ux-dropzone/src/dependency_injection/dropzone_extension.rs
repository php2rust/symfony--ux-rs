//! Port of `Symfony\UX\Dropzone\DependencyInjection\DropzoneExtension`.
//!
//! `load()` defines the `form.dropzone` form type service; `prepend()`
//! adds the `@Dropzone/form_theme.html.twig` form theme when
//! `TwigBundle` is there, and the package's `assets/dist` to the
//! `AssetMapper` paths when `AssetMapper` is there.
//!
//! PHP's `interface_exists(AssetMapperInterface::class)` is true: the
//! port is used with symfony-asset-mapper, as stimulus-bundle depends on
//! it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-dropzone src/DependencyInjection/DropzoneExtension.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::definition::Definition;
use symfony_dependency_injection::extension::{
    Extension, ExtensionInterface, PrependExtensionInterface,
};
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_finder::fs;

use crate::form::dropzone_type;

/// `DropzoneExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Dropzone\\DependencyInjection\\DropzoneExtension";

/// `__DIR__.'/../../assets/dist'`: this crate's copy of the package's
/// built JavaScript.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

/// `class DropzoneExtension extends Extension implements
/// PrependExtensionInterface`.
#[derive(Debug)]
pub struct DropzoneExtension {
    base: Extension,
}

impl Default for DropzoneExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl DropzoneExtension {
    /// `new DropzoneExtension()`.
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

impl PrependExtensionInterface for DropzoneExtension {
    /// `prepend($container)`.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        // Register the Dropzone form theme if TwigBundle is available
        let bundles = container.get_parameter("kernel.bundles")?;
        if isset(&bundles, "TwigBundle").is_some() {
            container.prepend_extension_config(
                "twig",
                php_array!["form_themes" => php_array!["@Dropzone/form_theme.html.twig"]],
            );
        }

        if Self::is_asset_mapper_available(container)? {
            container.prepend_extension_config(
                "framework",
                php_array![
                    "asset_mapper" => php_array![
                        "paths" => php_array![ASSETS_DIST => "@symfony/ux-dropzone"],
                    ],
                ],
            );
        }
        Ok(())
    }
}

impl ExtensionInterface for DropzoneExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, _configs: &[PhpArray], container: &mut ContainerBuilder) -> Result<()> {
        container
            .set_definition(
                "form.dropzone",
                Definition::new(Some(dropzone_type::CLASS), PhpArray::new()),
            )?
            .add_tag("form.type", PhpArray::new())
            .set_public(false);
        Ok(())
    }

    /// `getAlias()`: `dropzone`, by the naming convention.
    fn get_alias(&self) -> String {
        "dropzone".to_owned()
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
