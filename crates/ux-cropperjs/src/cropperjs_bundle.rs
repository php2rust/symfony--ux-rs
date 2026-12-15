//! Port of `Symfony\UX\Cropperjs\CropperjsBundle`.
//!
//! PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\UX\Cropperjs\DependencyInjection\CropperjsExtension` by name;
//! here the bundle returns it. Its path (`getPath()`, the package's
//! directory) is `vendor://symfony/ux-cropperjs`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-cropperjs src/CropperjsBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the bundle's extension is shared (Arc), as the kernel and container hold it"
)]

use std::sync::Arc;

use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::cropperjs_extension::CropperjsExtension;

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
pub const DIR: &str = "symfony/ux-cropperjs";

/// `class CropperjsBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct CropperjsBundle;

impl CropperjsBundle {
    /// `CropperjsBundle::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\Cropperjs\\CropperjsBundle";

    /// `new CropperjsBundle()`, installed in the vendor directory.
    #[must_use]
    pub fn new() -> Bundle<Self> {
        // getPath(): \dirname(__DIR__)
        Bundle::new(Self::CLASS, Self).with_path(format!("vendor://{DIR}"))
    }
}

impl BundleSubclass for CropperjsBundle {
    fn file_name(&self) -> String {
        format!("vendor://{DIR}/src/CropperjsBundle.php")
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(CropperjsExtension::new())))
    }
}
