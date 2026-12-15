//! Port of `Symfony\UX\Cropperjs\DependencyInjection\CropperjsExtension`.
//!
//! `load()` defines the `form.cropper` form type, the
//! `cropper.image_manager` image manager (made by
//! `ImageManager::usingDriver()` of the configured driver) and the
//! `cropper` factory; `prepend()` adds the package's `assets/dist` to the
//! `AssetMapper` paths when `AssetMapper` is there.
//!
//! PHP's `interface_exists(AssetMapperInterface::class)` is true: the
//! port is used with symfony-asset-mapper, as stimulus-bundle depends on
//! it. intervention/image is version 4 ([`InterventionImage::major()`]),
//! without intervention/image-driver-vips.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-cropperjs src/DependencyInjection/CropperjsExtension.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::definition::Definition;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::extension::{
    Extension, ExtensionInterface, PrependExtensionInterface,
};
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_finder::fs;

use crate::dependency_injection::configuration::Configuration;
use crate::factory::{cropper, cropper_interface};
use crate::form::cropper_type;
use crate::intervention::image_manager::{GD_DRIVER, IMAGE_MANAGER, IMAGICK_DRIVER, VIPS_DRIVER};
use crate::intervention::intervention_image::InterventionImage;

/// `CropperjsExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Cropperjs\\DependencyInjection\\CropperjsExtension";

/// `__DIR__.'/../../assets/dist'`: this crate's copy of the package's
/// built JavaScript.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

/// `class CropperjsExtension extends Extension implements
/// PrependExtensionInterface`.
#[derive(Debug)]
pub struct CropperjsExtension {
    base: Extension,
}

impl Default for CropperjsExtension {
    fn default() -> Self {
        Self::new()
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

/// `$config[$key]`, a string or `null`.
fn config_string(config: &PhpArray, key: &str) -> Option<String> {
    config
        .get(&Key::from(key))
        .filter(|value| !value.is_null())
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
}

impl CropperjsExtension {
    /// `new CropperjsExtension()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
        }
    }

    /// `createImageManagerDefinition($config)`.
    fn create_image_manager_definition(config: &PhpArray) -> Result<Definition> {
        let definition = Definition::new(Some(IMAGE_MANAGER), PhpArray::new());

        // InterventionImage::V2 === InterventionImage::major() is false:
        // the port has intervention/image 4.
        debug_assert_eq!(InterventionImage::V4, InterventionImage::major());

        definition
            .set_factory(Value::Array(PhpArray::list([
                Value::from(IMAGE_MANAGER),
                Value::from("usingDriver"),
            ])))
            .set_arguments(PhpArray::list([Self::resolve_driver(config)?]));
        Ok(definition)
    }

    /// `resolveDriver($config)`.
    fn resolve_driver(config: &PhpArray) -> Result<Value> {
        if let Some(driver_service) = config_string(config, "driver_service") {
            return Ok(Reference::new(driver_service).into());
        }

        let driver = config_string(config, "driver").unwrap_or_default();
        // class_exists(VipsDriver::class): intervention/image-driver-vips
        // is not installed.
        if driver == "vips" {
            return Err(Error::new(
                ErrorKind::Other("LogicException".to_owned()),
                "The \"vips\" cropperjs driver requires the \"intervention/image-driver-vips\" package. Try running \"composer require intervention/image-driver-vips\".",
            ));
        }

        Ok(Value::from(match driver.as_str() {
            "imagick" => IMAGICK_DRIVER,
            "vips" => VIPS_DRIVER,
            _ => GD_DRIVER,
        }))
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

impl PrependExtensionInterface for CropperjsExtension {
    /// `prepend($container)`.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        if !Self::is_asset_mapper_available(container)? {
            return Ok(());
        }

        container.prepend_extension_config(
            "framework",
            php_array![
                "asset_mapper" => php_array![
                    "paths" => php_array![ASSETS_DIST => "@symfony/ux-cropperjs"],
                ],
            ],
        );
        Ok(())
    }
}

impl ExtensionInterface for CropperjsExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, configs: &[PhpArray], container: &mut ContainerBuilder) -> Result<()> {
        let config = self.base.process_configuration(&Configuration, configs)?;

        container
            .set_definition(
                "form.cropper",
                Definition::new(Some(cropper_type::CLASS), PhpArray::new()),
            )?
            .add_tag("form.type", PhpArray::new())
            .set_public(false);

        container
            .set_definition(
                "cropper.image_manager",
                Self::create_image_manager_definition(&config)?,
            )?
            .set_public(false);

        container
            .set_definition(
                "cropper",
                Definition::new(Some(cropper::CLASS), PhpArray::new()),
            )?
            .add_argument(Reference::new("cropper.image_manager"))
            .set_public(false);

        container
            .set_alias(cropper_interface::CLASS, "cropper")?
            .set_public(false);
        Ok(())
    }

    /// `getAlias()`: `cropperjs`, by the naming convention.
    fn get_alias(&self) -> String {
        "cropperjs".to_owned()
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
