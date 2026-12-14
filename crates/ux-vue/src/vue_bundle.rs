//! Port of `Symfony\UX\Vue\VueBundle`.
//!
//! PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\UX\Vue\DependencyInjection\VueExtension` by name;
//! here the bundle returns it. Its path, the package's directory, is
//! `vendor://symfony/ux-vue` by default.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-vue src/VueBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the bundle's extension is shared (Arc), as the kernel and container hold it"
)]

use std::sync::Arc;

use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::vue_extension::VueExtension;

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
const DIR: &str = "symfony/ux-vue";

/// `class VueBundle extends Bundle`.
#[derive(Debug, Default, Clone)]
pub struct VueBundle {
    path: String,
}

impl VueBundle {
    /// `VueBundle::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\Vue\\VueBundle";

    /// `new VueBundle()`, installed in the vendor directory.
    #[must_use]
    pub fn new() -> Bundle<Self> {
        Self::at(format!("vendor://{DIR}"))
    }

    /// `new VueBundle()`, for the package installed at `path` (the
    /// root package of the package's own install, in its tests).
    #[must_use]
    pub fn at(path: impl Into<String>) -> Bundle<Self> {
        let path = path.into();
        // getPath(): \dirname(__DIR__)
        Bundle::new(Self::CLASS, Self { path: path.clone() }).with_path(path)
    }
}

impl BundleSubclass for VueBundle {
    fn file_name(&self) -> String {
        format!("{}/src/VueBundle.php", self.path)
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(VueExtension::new())))
    }
}
