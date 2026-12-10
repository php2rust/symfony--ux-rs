//! Port of `Symfony\UX\LiveComponent\LiveComponentBundle`.
//!
//! The bundle adds [`OptionalDependencyPass`], [`ComponentDefaultActionPass`]
//! and [`LiveComponentPass`] and has the `live_component` extension.
//! PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\UX\LiveComponent\DependencyInjection\LiveComponentExtension`
//! by name; here the bundle returns it. Its path, the package's
//! directory, is `vendor://symfony/ux-live-component` (see
//! [`symfony_finder::embedded`]), which holds the package's `templates/`
//! (`@LiveComponent/...`), copied in this crate's `templates/`, and its
//! `config/routes.php` ([`crate::config`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/LiveComponentBundle.php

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

use crate::dependency_injection::compiler::component_default_action_pass::ComponentDefaultActionPass;
use crate::dependency_injection::compiler::live_component_pass::LiveComponentPass;
use crate::dependency_injection::compiler::optional_dependency_pass::OptionalDependencyPass;
use crate::dependency_injection::live_component_extension::LiveComponentExtension;

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
const DIR: &str = "symfony/ux-live-component";

/// The package's `templates/` directory.
const TEMPLATES: &[(&str, &[u8])] = &[
    (
        "deferred.html.twig",
        include_bytes!("../templates/deferred.html.twig"),
    ),
    (
        "form_theme.html.twig",
        include_bytes!("../templates/form_theme.html.twig"),
    ),
];

/// `final class LiveComponentBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct LiveComponentBundle;

impl LiveComponentBundle {
    /// `LiveComponentBundle::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\LiveComponent\\LiveComponentBundle";

    /// `LiveComponentBundle::HYDRATION_EXTENSION_TAG`.
    pub const HYDRATION_EXTENSION_TAG: &'static str = "live_component.hydration_extension";

    /// `new LiveComponentBundle()`.
    #[must_use]
    pub fn new() -> Bundle<Self> {
        for (file, contents) in TEMPLATES {
            embedded::embed(&format!("{DIR}/templates/{file}"), contents);
        }
        // getPath(): \dirname(__DIR__)
        Self::at(format!("vendor://{DIR}"))
    }

    /// `new LiveComponentBundle()` in the package's own checkout, where
    /// `\dirname(__DIR__)` is `path` (the root package of upstream's
    /// test kernel).
    #[must_use]
    pub fn at(path: impl Into<String>) -> Bundle<Self> {
        Bundle::new(Self::CLASS, Self).with_path(path)
    }
}

impl BundleSubclass for LiveComponentBundle {
    fn file_name(&self) -> String {
        format!("vendor://{DIR}/src/LiveComponentBundle.php")
    }

    /// `build($container)`.
    fn build(_bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        // must run before Symfony\Component\Serializer\DependencyInjection\SerializerPass
        container.add_compiler_pass(
            Pass::new(OptionalDependencyPass::new()),
            PassType::BeforeOptimization,
            100,
        )?;
        container.add_compiler_pass(
            Pass::new(ComponentDefaultActionPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        container.add_compiler_pass(
            Pass::new(LiveComponentPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(LiveComponentExtension::new())))
    }
}
