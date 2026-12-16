//! Port of `Symfony\UX\Turbo\TurboBundle`: the Turbo Stream format and
//! media type, and the bundle with its compiler passes.
//!
//! PHP's `Bundle::createContainerExtension()` finds `TurboExtension` by
//! name; here the bundle returns it. Its path (`getPath()`, the package's
//! directory) is `vendor://symfony/ux-turbo`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/TurboBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the bundle's extension is shared (Arc), as the kernel and container hold it"
)]

use std::sync::Arc;

use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::compiler::register_mercure_hubs_pass::RegisterMercureHubsPass;
use crate::dependency_injection::turbo_extension::TurboExtension;

/// `TurboBundle::class`.
pub const CLASS: &str = "Symfony\\UX\\Turbo\\TurboBundle";
/// `TurboBundle::STREAM_FORMAT`.
pub const STREAM_FORMAT: &str = "turbo_stream";
/// `TurboBundle::STREAM_MEDIA_TYPE`.
pub const STREAM_MEDIA_TYPE: &str = "text/vnd.turbo-stream.html";

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
pub const DIR: &str = "symfony/ux-turbo";

/// `final class TurboBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TurboBundle;

impl TurboBundle {
    /// `new TurboBundle()`, installed in the vendor directory.
    #[must_use]
    pub fn new() -> Bundle<Self> {
        Bundle::new(CLASS, Self).with_path(format!("vendor://{DIR}"))
    }
}

/// The anonymous pass of `build()`: removes the Doctrine listener when
/// there is no broadcaster.
#[derive(Debug, Clone, Copy)]
struct RemoveUnusedDoctrineListenerPass;

impl CompilerPassInterface for RemoveUnusedDoctrineListenerPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface@anonymous"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("turbo.broadcaster.imux") {
            return Ok(());
        }

        let argument = container
            .get_definition("turbo.broadcaster.imux")?
            .argument(0)?;
        let has_values = IteratorArgument::from_value(&argument)
            .is_some_and(|iterator| !iterator.values().is_empty());
        if !has_values {
            container.remove_definition("turbo.doctrine.event_listener");
        }
        Ok(())
    }
}

impl BundleSubclass for TurboBundle {
    fn file_name(&self) -> String {
        format!("vendor://{DIR}/src/TurboBundle.php")
    }

    /// `build($container)`.
    fn build(_bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(RegisterMercureHubsPass),
            PassType::BeforeOptimization,
            0,
        )?;
        container.add_compiler_pass(
            Pass::new(RemoveUnusedDoctrineListenerPass),
            PassType::BeforeRemoving,
            0,
        )?;
        Ok(())
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(TurboExtension::default())))
    }
}
