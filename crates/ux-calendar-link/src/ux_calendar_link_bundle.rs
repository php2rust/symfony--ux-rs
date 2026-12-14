//! Port of `Symfony\UX\CalendarLink\UXCalendarLinkBundle`: a bundle that
//! is its own configurable extension (`ux_calendar_link`), with no
//! configuration of its own.
//!
//! The bundle's directory is `vendor://symfony/ux-calendar-link` (see
//! [`symfony_finder::embedded`]), so `loadExtension()` imports
//! `config/services.php` as upstream does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/UXCalendarLinkBundle.php

use php_value::{PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::AbstractBundleSubclass;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{IgnoreErrors, PhpFile, SharedContainer};
use symfony_finder::embedded;
use symfony_http_kernel::bundle::AbstractBundle;

use crate::config::{SERVICES_PHP, services_php};

/// `UXCalendarLinkBundle::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\UXCalendarLinkBundle";

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
pub const DIR: &str = "symfony/ux-calendar-link";

/// `$extensionAlias`.
const EXTENSION_ALIAS: &str = "ux_calendar_link";

/// `final class UXCalendarLinkBundle extends AbstractBundle`: the
/// subclass's methods; [`UxCalendarLinkBundle::bundle`] is `new
/// UXCalendarLinkBundle()`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UxCalendarLinkBundle;

impl UxCalendarLinkBundle {
    /// `new UXCalendarLinkBundle()`, installed in the vendor directory.
    #[must_use]
    pub fn bundle() -> AbstractBundle<Self> {
        let dir = embedded::embed(DIR, b"");
        embedded::embed(&format!("{DIR}/src/UXCalendarLinkBundle.php"), b"");
        // getPath(): \dirname(__DIR__)
        AbstractBundle::new(CLASS, Self)
            .with_path(dir)
            .with_extension_alias(EXTENSION_ALIAS)
    }
}

impl ConfigurableInterface for UxCalendarLinkBundle {
    /// `AbstractBundle::configure()`: no configuration.
    fn configure(&self, _definition: &DefinitionConfigurator) -> Result<(), ConfigError> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{DIR}/src/UXCalendarLinkBundle.php").into_bytes()
    }
}

impl ConfigurableExtensionInterface for UxCalendarLinkBundle {
    /// `prependExtension()`: the bundle does not override it, so it does
    /// nothing.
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
        vec![(format!("vendor://{SERVICES_PHP}"), services_php())]
    }
}

impl AbstractBundleSubclass for UxCalendarLinkBundle {}
