//! Port of `Symfony\UX\Notify\NotifyBundle`.
//!
//! PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\UX\Notify\DependencyInjection\NotifyExtension` by name; here
//! the bundle returns it. Its path (`getPath()`, the package's directory)
//! is `vendor://symfony/ux-notify`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-notify src/NotifyBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the bundle's extension is shared (Arc), as the kernel and container hold it"
)]

use std::sync::Arc;

use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::notify_extension::NotifyExtension;

/// `NotifyBundle::class`.
pub const CLASS: &str = "Symfony\\UX\\Notify\\NotifyBundle";

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
pub const DIR: &str = "symfony/ux-notify";

/// `class NotifyBundle extends Bundle`.
#[derive(Debug, Default, Clone)]
pub struct NotifyBundle {
    path: String,
}

impl NotifyBundle {
    /// `new NotifyBundle()`, installed in the vendor directory.
    #[must_use]
    pub fn new() -> Bundle<Self> {
        Self::at(format!("vendor://{DIR}"))
    }

    /// `new NotifyBundle()`, for the package installed at `path` (the
    /// root package of the package's own install, in its tests).
    #[must_use]
    pub fn at(path: impl Into<String>) -> Bundle<Self> {
        let path = path.into();
        // getPath(): \dirname(__DIR__)
        Bundle::new(CLASS, Self { path: path.clone() }).with_path(path)
    }
}

impl BundleSubclass for NotifyBundle {
    fn file_name(&self) -> String {
        format!("{}/src/NotifyBundle.php", self.path)
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(NotifyExtension::new())))
    }
}
