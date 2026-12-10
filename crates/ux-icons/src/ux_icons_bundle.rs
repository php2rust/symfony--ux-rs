//! Port of `Symfony\UX\Icons\UXIconsBundle`: the bundle, which has the
//! `ux_icons` extension.
//!
//! PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\UX\Icons\DependencyInjection\UXIconsExtension` by name; here
//! the bundle returns it. Its path, the package's directory, is
//! `vendor://symfony/ux-icons` (see [`symfony_finder::embedded`]), which
//! holds the package's `config/` ([`crate::config`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons src/UXIconsBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the bundle's extension is shared (Arc), as the kernel and container hold it"
)]

use std::sync::Arc;

use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::ux_icons_extension::UXIconsExtension;

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
const DIR: &str = "symfony/ux-icons";

/// `final class UXIconsBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UXIconsBundle;

impl UXIconsBundle {
    /// `UXIconsBundle::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\Icons\\UXIconsBundle";

    /// `new UXIconsBundle()`.
    #[must_use]
    pub fn new() -> Bundle<Self> {
        // getPath(): \dirname(__DIR__)
        Self::at(format!("vendor://{DIR}"))
    }

    /// `new UXIconsBundle()` in the package's own checkout, where
    /// `\dirname(__DIR__)` is `path` (the root package of upstream's
    /// test kernel).
    #[must_use]
    pub fn at(path: impl Into<String>) -> Bundle<Self> {
        Bundle::new(Self::CLASS, Self).with_path(path)
    }
}

impl BundleSubclass for UXIconsBundle {
    fn file_name(&self) -> String {
        format!("vendor://{DIR}/src/UXIconsBundle.php")
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(UXIconsExtension::new())))
    }
}
