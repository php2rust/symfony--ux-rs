//! Port of `Symfony\UX\Map\UXMapBundle`.
//!
//! The bundle's configuration (`ux_map.renderer`,
//! `ux_map.google_maps.default_map_id`), its services
//! (`config/services.php`, and `config/twig_component.php` when
//! `TwigComponent` is there), the renderer factories of the installed
//! bridges, and the package's `assets/dist` for `AssetMapper`.
//!
//! PHP's `interface_exists(AssetMapperInterface::class)` is true: the
//! port is used with symfony-asset-mapper, as stimulus-bundle depends on
//! it. A bridge is installed when its renderer factory class is in the
//! container's class registry (the bridge crate's `register_classes()`)
//! and Composer's data has its package, as `willBeAvailable()` checks.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/UXMapBundle.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::AbstractBundleSubclass;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{IgnoreErrors, PhpFile, SharedContainer, lock};
use symfony_finder::{embedded, fs};
use symfony_http_kernel::bundle::AbstractBundle;

use crate::bridges::BRIDGES;
use crate::config;
use crate::renderer::null_renderer_factory::CLASS as NULL_RENDERER_FACTORY;

/// `UXMapBundle::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\UXMapBundle";

/// The package's directory under `vendor://`.
pub const DIR: &str = "symfony/ux-map";

/// `$extensionAlias`.
const EXTENSION_ALIAS: &str = "ux_map";

/// `TwigComponentBundle::class`.
const TWIG_COMPONENT_BUNDLE: &str = "Symfony\\UX\\TwigComponent\\TwigComponentBundle";

/// The package's built JavaScript: `__DIR__.'/../assets/dist'`.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

/// `final class UXMapBundle extends AbstractBundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UxMapBundle;

impl UxMapBundle {
    /// `new UXMapBundle()`.
    #[must_use]
    pub fn bundle() -> AbstractBundle<Self> {
        let dir = embedded::embed(DIR, b"");
        embedded::embed(&format!("{DIR}/src/UXMapBundle.php"), b"");
        // getPath(): \dirname(__DIR__)
        AbstractBundle::new(CLASS, Self)
            .with_path(dir)
            .with_extension_alias(EXTENSION_ALIAS)
    }

    /// `prependExtension()`: the package's `assets/dist` (and those of
    /// the installed bridges, which ship none here) for `AssetMapper`.
    pub fn prepend(container: &mut ContainerBuilder) -> DiResult<()> {
        if !Self::is_asset_mapper_available(container)? {
            return Ok(());
        }

        let paths = php_array![ASSETS_DIST => "@symfony/ux-map"];

        container.prepend_extension_config(
            "framework",
            php_array!["asset_mapper" => php_array!["paths" => paths]],
        );
        Ok(())
    }

    /// `isAssetMapperAvailable($builder)`.
    fn is_asset_mapper_available(container: &ContainerBuilder) -> DiResult<bool> {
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

/// `$value[$key]` when it is set and not null.
fn isset(value: &Value, key: &str) -> Option<Value> {
    value
        .as_array()
        .and_then(|array| array.get(&Key::from(key)))
        .filter(|v| !v.is_null())
        .cloned()
}

impl ConfigurableInterface for UxMapBundle {
    fn configure(&self, definition: &DefinitionConfigurator) -> Result<(), ConfigError> {
        definition
            .root_node()
            .children()
            .scalar_node("renderer")?
            .default_null()?
            .end()
            .array_node("google_maps", None)?
            .add_defaults_if_not_set()
            .children()
            .scalar_node("default_map_id")?
            .default_null()?
            .end()
            .end()
            .end()
            .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{DIR}/src/UXMapBundle.php").into_bytes()
    }
}

impl ConfigurableExtensionInterface for UxMapBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        Self::prepend(&mut lock(container))
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        configurator.import(
            "../config/services.php",
            None,
            IgnoreErrors::Bool(false),
            &Value::Null,
        )?;

        let renderer = isset(&Value::Array(config.clone()), "renderer")
            .unwrap_or_else(|| Value::from("null://null"));

        let (twig_component, bridges) = {
            let builder = lock(container);
            let twig_component = builder.will_be_available(
                "symfony/ux-twig-component",
                TWIG_COMPONENT_BUNDLE,
                &["symfony/ux-map"],
            );
            let bridges: Vec<_> = BRIDGES
                .iter()
                .filter(|bridge| {
                    builder.will_be_available(
                        &format!("symfony/ux-{}-map", bridge.name),
                        bridge.renderer_factory,
                        &["symfony/ux-map"],
                    )
                })
                .collect();
            drop(builder);
            (twig_component, bridges)
        };

        if twig_component {
            configurator.import(
                "../config/twig_component.php",
                None,
                IgnoreErrors::Bool(false),
                &Value::Null,
            )?;
        }

        let renderer_dsn = renderer.to_php_string().unwrap_or_default();
        if renderer_dsn.as_bytes().starts_with(b"null://") {
            let names: Vec<Value> = BRIDGES
                .iter()
                .map(|bridge| Value::from(format!("symfony/ux-{}-map", bridge.name)))
                .collect();
            configurator
                .services()?
                .set(
                    Some("ux_map.renderer_factory.null"),
                    Some(NULL_RENDERER_FACTORY),
                )?
                .arg(0, Value::Array(PhpArray::list(names)))?
                .tag("ux_map.renderer_factory", PhpArray::new())?;
        }

        let renderers = php_array!["default" => renderer];
        configurator
            .services()?
            .get("ux_map.renderers")?
            .arg(0, Value::Array(renderers))?;

        for bridge in bridges {
            let renderer_factory_name = format!("ux_map.renderer_factory.{}", bridge.name);
            configurator
                .services()?
                .set(Some(&renderer_factory_name), Some(bridge.renderer_factory))?
                .parent("ux_map.renderer_factory.abstract")?
                .tag("ux_map.renderer_factory", PhpArray::new())?;

            if bridge.name == "google" {
                let default_map_id = isset(&Value::Array(config.clone()), "google_maps")
                    .and_then(|google_maps| isset(&google_maps, "default_map_id"))
                    .unwrap_or(Value::Null);
                configurator
                    .services()?
                    .get(&renderer_factory_name)?
                    .args(php_array!["$defaultMapId" => default_map_id])?;
            }
        }

        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        config::php_files()
    }
}

impl AbstractBundleSubclass for UxMapBundle {}
