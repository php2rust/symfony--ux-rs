//! Port of `Symfony\UX\Toolkit\UXToolkitBundle`.
//!
//! The bundle's configuration (`ux_toolkit.preview`), its services
//! (`config/services.php`) and `PreviewPass`. The rest of the preview
//! wiring (`prependExtension()` and `config/preview.php`) is not ported
//! yet: the configuration accepts `preview`, and the bundle does not
//! wire it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-toolkit src/UXToolkitBundle.php

use php_value::{PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::AbstractBundleSubclass;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{IgnoreErrors, PhpFile, SharedContainer};
use symfony_finder::embedded;
use symfony_http_kernel::bundle::AbstractBundle;

use crate::config;
use crate::dependency_injection::preview_pass::PreviewPass;

/// `UXToolkitBundle::class`.
pub const CLASS: &str = "Symfony\\UX\\Toolkit\\UXToolkitBundle";

/// The package's directory under `vendor://`.
pub const DIR: &str = "symfony/ux-toolkit";

/// `$extensionAlias`.
const EXTENSION_ALIAS: &str = "ux_toolkit";

/// `class UXToolkitBundle extends AbstractBundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UxToolkitBundle;

impl UxToolkitBundle {
    /// `new UXToolkitBundle()`: its `getPath()` is the package's
    /// directory, this crate's (where `templates/` and `kits/` are).
    #[must_use]
    pub fn bundle() -> AbstractBundle<Self> {
        Self::at(env!("CARGO_MANIFEST_DIR"))
    }

    /// `new UXToolkitBundle()` of a package installed at `path` (its
    /// `getPath()`, where `TwigBundle` finds `templates/`).
    #[must_use]
    pub fn at(path: impl Into<String>) -> AbstractBundle<Self> {
        embedded::embed(&format!("{DIR}/src/UXToolkitBundle.php"), b"");
        AbstractBundle::new(CLASS, Self)
            .with_path(path)
            .with_extension_alias(EXTENSION_ALIAS)
    }
}

impl ConfigurableInterface for UxToolkitBundle {
    fn configure(&self, definition: &DefinitionConfigurator) -> Result<(), ConfigError> {
        definition
            .root_node()
            .children()
            .array_node("preview", None)?
            .info("Wires the preview assets of kits into AssetMapper, Tailwind and the importmap.")
            .can_be_enabled(None)?
            .children()
            .array_node("kits", None)?
            .info("The kits to preview: names of kits shipped with the Toolkit, or directories of external kits, absolute or relative to the project directory. Defaults to every kit shipped with the Toolkit.")
            .perform_no_deep_merging()
            .scalar_prototype()?
            .end()
            .end()
            .end()
            .end()
            .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{DIR}/src/UXToolkitBundle.php").into_bytes()
    }
}

impl ConfigurableExtensionInterface for UxToolkitBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> DiResult<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        _config: &PhpArray,
        configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> DiResult<()> {
        configurator.import(
            "../config/services.php",
            None,
            IgnoreErrors::Bool(false),
            &Value::Null,
        )?;
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        config::php_files()
    }
}

impl AbstractBundleSubclass for UxToolkitBundle {
    /// `build($container)`: `parent::build()` does nothing; adds
    /// [`PreviewPass`].
    fn build(&self, container: &mut ContainerBuilder) -> DiResult<()> {
        container.add_compiler_pass(Pass::new(PreviewPass), PassType::BeforeOptimization, 0)?;
        Ok(())
    }
}
