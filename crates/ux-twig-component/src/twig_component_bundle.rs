//! Port of `Symfony\UX\TwigComponent\TwigComponentBundle`: the bundle,
//! which adds [`TwigComponentPass`] and
//! [`ComponentListenerScopesPass`] and has the `twig_component`
//! extension.
//!
//! PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\UX\TwigComponent\DependencyInjection\TwigComponentExtension`
//! by name; here the bundle returns it. Its path, the package's
//! directory, is `vendor://symfony/ux-twig-component` (see
//! [`symfony_finder::embedded`]), which holds the package's
//! `templates/` (the profiler panel, `@TwigComponent/Collector/...`),
//! copied in this crate's `templates/`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-twig-component src/TwigComponentBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the bundle's extension is shared (Arc), as the kernel and container hold it"
)]

use std::sync::Arc;

use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_finder::embedded;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::compiler::component_listener_scopes_pass::ComponentListenerScopesPass;
use crate::dependency_injection::compiler::twig_component_pass::TwigComponentPass;
use crate::dependency_injection::twig_component_extension::TwigComponentExtension;

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
const DIR: &str = "symfony/ux-twig-component";

/// The package's `templates/` directory.
const TEMPLATES: &[(&str, &[u8])] = &[
    (
        "Collector/chevron-down.svg",
        include_bytes!("../templates/Collector/chevron-down.svg"),
    ),
    (
        "Collector/icon.svg",
        include_bytes!("../templates/Collector/icon.svg"),
    ),
    (
        "Collector/twig_component.html.twig",
        include_bytes!("../templates/Collector/twig_component.html.twig"),
    ),
];

/// `final class TwigComponentBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TwigComponentBundle;

impl TwigComponentBundle {
    /// `TwigComponentBundle::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\TwigComponent\\TwigComponentBundle";

    /// `new TwigComponentBundle()`.
    #[must_use]
    pub fn new() -> Bundle<Self> {
        for (file, contents) in TEMPLATES {
            embedded::embed(&format!("{DIR}/templates/{file}"), contents);
        }
        // getPath(): \dirname(__DIR__)
        Bundle::new(Self::CLASS, Self).with_path(format!("vendor://{DIR}"))
    }
}

impl BundleSubclass for TwigComponentBundle {
    fn file_name(&self) -> String {
        format!("vendor://{DIR}/src/TwigComponentBundle.php")
    }

    fn build(_bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(TwigComponentPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        // after RegisterListenersPass, which adds the listeners to the event dispatcher
        container.add_compiler_pass(
            Pass::new(ComponentListenerScopesPass::new()),
            PassType::BeforeRemoving,
            -8,
        )?;
        Ok(())
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(TwigComponentExtension::new())))
    }
}
