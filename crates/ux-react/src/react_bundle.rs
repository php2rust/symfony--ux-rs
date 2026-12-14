//! Port of `Symfony\UX\React\ReactBundle`: the bundle, which has the
//! `react` extension.
//!
//! PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\UX\React\DependencyInjection\ReactExtension` by name;
//! here the bundle returns it. Its path (`getPath()`: the package's
//! directory) is `vendor://symfony/ux-react`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-react src/ReactBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the bundle's extension is shared (Arc), as the kernel and container hold it"
)]

use std::sync::Arc;

use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::react_extension::ReactExtension;

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
const DIR: &str = "symfony/ux-react";

/// `class ReactBundle extends Bundle` (`@final`).
#[derive(Debug, Default, Clone, Copy)]
pub struct ReactBundle;

impl ReactBundle {
    /// `ReactBundle::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\React\\ReactBundle";

    /// `new ReactBundle()`.
    #[must_use]
    pub fn new() -> Bundle<Self> {
        Self::at(format!("vendor://{DIR}"))
    }

    /// `new ReactBundle()` in the package's own checkout, where
    /// `getPath()` (`\dirname(__DIR__)`) is `path` (the root package of
    /// upstream's test kernel).
    #[must_use]
    pub fn at(path: impl Into<String>) -> Bundle<Self> {
        Bundle::new(Self::CLASS, Self).with_path(path)
    }
}

impl BundleSubclass for ReactBundle {
    fn file_name(&self) -> String {
        format!("vendor://{DIR}/src/ReactBundle.php")
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(ReactExtension::new())))
    }
}
