//! Port of `Symfony\UX\StimulusBundle\DependencyInjection\Compiler\RemoveAssetMapperServicesCompiler`.
//!
//! Removes the `AssetMapper` services when there is no `asset_mapper`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/stimulus-bundle src/DependencyInjection/Compiler/RemoveAssetMapperServicesCompiler.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `class RemoveAssetMapperServicesCompiler implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveAssetMapperServicesCompiler;

impl RemoveAssetMapperServicesCompiler {
    /// `RemoveAssetMapperServicesCompiler::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\StimulusBundle\\DependencyInjection\\Compiler\\RemoveAssetMapperServicesCompiler";

    /// `new RemoveAssetMapperServicesCompiler()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for RemoveAssetMapperServicesCompiler {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// `process($container)`.
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("asset_mapper") {
            container.remove_definition("stimulus.asset_mapper.controllers_map_generator");
            container.remove_definition("stimulus.asset_mapper.loader_javascript_compiler");
        }
        Ok(())
    }
}
