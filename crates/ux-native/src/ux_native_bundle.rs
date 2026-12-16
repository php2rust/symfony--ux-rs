//! Port of `Symfony\UX\Native\UXNativeBundle`: the bundle, its
//! configuration and its services.
//!
//! It has the `ux_native` configuration (`output_dir`), the services
//! (`config/services.php`, and `config/debug.php` when `kernel.debug` is
//! true), the configuration compiler pass, the autoconfiguration of
//! `#[AsNativeConfigurationProvider]` classes and the `MakerBundle`
//! command service.
//!
//! The `MakerBundle` command (`MakeNativeBridgeController`) is registered
//! by its class name only: symfony/maker-bundle is not ported, and the
//! service is only made by `MakerBundle`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/UXNativeBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the container takes the autoconfiguration callback as an Arc"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::AbstractBundleSubclass;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{IgnoreErrors, PhpFile, SharedContainer, lock};
use symfony_finder::embedded;
use symfony_http_kernel::bundle::AbstractBundle;

use crate::attribute::as_native_configuration_provider::CLASS as AS_NATIVE_CONFIGURATION_PROVIDER;
use crate::config;
use crate::configuration_compiler_pass::{ConfigurationCompilerPass, PROVIDER_TAG};

/// `UXNativeBundle::class`.
pub const CLASS: &str = "Symfony\\UX\\Native\\UXNativeBundle";

/// The package's directory under `vendor://`.
pub const DIR: &str = "symfony/ux-native";

/// `$extensionAlias`.
const EXTENSION_ALIAS: &str = "ux_native";

/// `MakeNativeBridgeController::class` (symfony/maker-bundle's
/// `make:native-bridge-controller`, not ported).
pub const MAKE_NATIVE_BRIDGE_CONTROLLER: &str =
    "Symfony\\UX\\Native\\Maker\\MakeNativeBridgeController";

/// `class UXNativeBundle extends AbstractBundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UxNativeBundle;

impl UxNativeBundle {
    /// `new UXNativeBundle()`.
    #[must_use]
    pub fn bundle() -> AbstractBundle<Self> {
        // getPath(): \dirname(__DIR__), the package directory (a
        // directory of the embedded files holds a file).
        embedded::embed(&format!("{DIR}/composer.json"), b"");
        embedded::embed(&format!("{DIR}/src/UXNativeBundle.php"), b"");
        Self::at(format!("vendor://{DIR}"))
    }

    /// `new UXNativeBundle()` of a package installed at `path` (its
    /// `getPath()`).
    #[must_use]
    pub fn at(path: impl Into<String>) -> AbstractBundle<Self> {
        AbstractBundle::new(CLASS, Self)
            .with_path(path)
            .with_extension_alias(EXTENSION_ALIAS)
    }
}

impl ConfigurableInterface for UxNativeBundle {
    /// `configure($definition)`.
    fn configure(&self, definition: &DefinitionConfigurator) -> Result<(), ConfigError> {
        definition
            .root_node()
            .children()
            .scalar_node("output_dir")?
            .default_null()?
            .info("Directory where configuration JSON files are written. Defaults to %kernel.project_dir%/public.")
            .end()
            .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{DIR}/src/UXNativeBundle.php").into_bytes()
    }
}

impl ConfigurableExtensionInterface for UxNativeBundle {
    /// No `prependExtension()`.
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> DiResult<()> {
        Ok(())
    }

    /// `loadExtension($config, $container, $builder)`.
    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        let debug = {
            let mut builder = lock(container);
            let output_dir = match config.get(&Key::from("output_dir")) {
                Some(dir) if !dir.is_null() => dir.clone(),
                _ => {
                    let project_dir = builder.get_parameter("kernel.project_dir")?;
                    let project_dir = project_dir
                        .to_php_string()
                        .map_or_else(String::new, |dir| dir.to_string_lossy().into_owned());
                    Value::from(format!("{project_dir}/public"))
                }
            };
            builder
                .get_parameter_bag_mut()
                .set("ux_native.output_dir", output_dir)?;
            builder.has_parameter("kernel.debug")
                && builder.get_parameter("kernel.debug")?.is_truthy()
        };

        let import =
            |file: &str| configurator.import(file, None, IgnoreErrors::Bool(false), &Value::Null);
        import("../config/services.php")?;

        if debug {
            import("../config/debug.php")?;
        }

        configurator
            .services()?
            .set(
                Some("ux.native.make_native_bridge_controller"),
                Some(MAKE_NATIVE_BRIDGE_CONTROLLER),
            )?
            .tag("maker.command", PhpArray::new())?
            .args(php_array!["%kernel.project_dir%"])?;

        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        config::php_files()
    }
}

impl AbstractBundleSubclass for UxNativeBundle {
    /// `build($container)`.
    fn build(&self, container: &mut ContainerBuilder) -> DiResult<()> {
        container.add_compiler_pass(
            Pass::new(ConfigurationCompilerPass),
            PassType::BeforeOptimization,
            0,
        )?;

        container.register_attribute_for_autoconfiguration(
            AS_NATIVE_CONFIGURATION_PROVIDER,
            Arc::new(|definition, _attribute, _reflector| {
                definition.add_tag(PROVIDER_TAG, PhpArray::new());
                Ok(())
            }),
        );
        Ok(())
    }
}
