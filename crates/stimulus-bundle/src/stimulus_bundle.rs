//! Port of `Symfony\UX\StimulusBundle\StimulusBundle`.
//!
//! The bundle adds [`RemoveAssetMapperServicesCompiler`] and has the
//! `stimulus` extension. PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\UX\StimulusBundle\DependencyInjection\StimulusExtension` by
//! name; here the bundle returns it. Its path, the package's directory,
//! is `vendor://symfony/stimulus-bundle` (see
//! [`symfony_finder::embedded`]), which holds the package's `config/`
//! ([`crate::config`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/stimulus-bundle src/StimulusBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the bundle's extension is shared (Arc), as the kernel and container hold it"
)]

use std::sync::Arc;

use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::compiler::remove_asset_mapper_services_compiler::RemoveAssetMapperServicesCompiler;
use crate::dependency_injection::stimulus_extension::StimulusExtension;

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
const DIR: &str = "symfony/stimulus-bundle";

/// `final class StimulusBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct StimulusBundle;

impl StimulusBundle {
    /// `StimulusBundle::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\StimulusBundle\\StimulusBundle";

    /// `new StimulusBundle()`.
    #[must_use]
    pub fn new() -> Bundle<Self> {
        // getPath(): \dirname(__DIR__)
        Bundle::new(Self::CLASS, Self).with_path(format!("vendor://{DIR}"))
    }
}

impl BundleSubclass for StimulusBundle {
    fn file_name(&self) -> String {
        format!("vendor://{DIR}/src/StimulusBundle.php")
    }

    /// `build($container)`.
    fn build(_bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(RemoveAssetMapperServicesCompiler::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(StimulusExtension::new())))
    }
}
