//! Port of `Symfony\UX\Translator\UxTranslatorBundle`.
//!
//! PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\UX\Translator\DependencyInjection\UxTranslatorExtension` by
//! name; here the bundle returns it. Its path (`getPath()`, the package's
//! directory) is `vendor://symfony/ux-translator`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/UxTranslatorBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the bundle's extension is shared (Arc), as the kernel and container hold it"
)]

use std::sync::Arc;

use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::ux_translator_extension::UxTranslatorExtension;

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
pub const DIR: &str = "symfony/ux-translator";

/// `class UxTranslatorBundle extends Bundle` (`@final`).
#[derive(Debug, Default, Clone, Copy)]
pub struct UxTranslatorBundle;

impl UxTranslatorBundle {
    /// `UxTranslatorBundle::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\Translator\\UxTranslatorBundle";

    /// `new UxTranslatorBundle()`, installed in the vendor directory.
    #[must_use]
    pub fn new() -> Bundle<Self> {
        // getPath(): \dirname(__DIR__)
        Bundle::new(Self::CLASS, Self).with_path(format!("vendor://{DIR}"))
    }
}

impl BundleSubclass for UxTranslatorBundle {
    fn file_name(&self) -> String {
        format!("vendor://{DIR}/src/UxTranslatorBundle.php")
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(UxTranslatorExtension::new())))
    }
}
