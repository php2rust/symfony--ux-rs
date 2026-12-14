//! Port of `Symfony\UX\Dropzone\DropzoneBundle`.
//!
//! PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\UX\Dropzone\DependencyInjection\DropzoneExtension` by name;
//! here the bundle returns it. Its path, the package's directory, is
//! `vendor://symfony/ux-dropzone`, where the bundle embeds the package's
//! `templates/` (the `@Dropzone` Twig namespace).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-dropzone src/DropzoneBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the bundle's extension is shared (Arc), as the kernel and container hold it"
)]

use std::sync::Arc;

use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_finder::embedded;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::dropzone_extension::DropzoneExtension;

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
pub const DIR: &str = "symfony/ux-dropzone";

/// The package's `templates/` directory.
const TEMPLATES: &[(&str, &[u8])] = &[(
    "form_theme.html.twig",
    include_bytes!("../templates/form_theme.html.twig"),
)];

/// `class DropzoneBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DropzoneBundle;

impl DropzoneBundle {
    /// `DropzoneBundle::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\Dropzone\\DropzoneBundle";

    /// `new DropzoneBundle()`, installed in the vendor directory.
    #[must_use]
    pub fn new() -> Bundle<Self> {
        for (file, contents) in TEMPLATES {
            embedded::embed(&format!("{DIR}/templates/{file}"), contents);
        }
        // getPath(): \dirname(__DIR__)
        Bundle::new(Self::CLASS, Self).with_path(format!("vendor://{DIR}"))
    }
}

impl BundleSubclass for DropzoneBundle {
    fn file_name(&self) -> String {
        format!("vendor://{DIR}/src/DropzoneBundle.php")
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(DropzoneExtension::new())))
    }
}
