//! Port of `Symfony\UX\LiveComponent\DependencyInjection\Compiler\OptionalDependencyPass`.
//!
//! Registers the Doctrine entity hydration extension when there is
//! `doctrine`, and puts the live component subscriber in test mode when
//! there is `test.client`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/DependencyInjection/Compiler/OptionalDependencyPass.php

use php_value::{PhpArray, Value};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

use crate::dependency_injection::live_component_extension::HYDRATION_EXTENSION_TAG;

/// `DoctrineEntityHydrationExtension::class`.
const DOCTRINE_ENTITY_HYDRATION_EXTENSION: &str =
    "Symfony\\UX\\LiveComponent\\Hydration\\DoctrineEntityHydrationExtension";

/// `final class OptionalDependencyPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OptionalDependencyPass;

impl OptionalDependencyPass {
    /// `OptionalDependencyPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\UX\\LiveComponent\\DependencyInjection\\Compiler\\OptionalDependencyPass";

    /// `new OptionalDependencyPass()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for OptionalDependencyPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// `process($container)`.
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if container.has_definition("doctrine") {
            container
                .register(
                    "ux.live_component.doctrine_entity_hydration_extension",
                    Some(DOCTRINE_ENTITY_HYDRATION_EXTENSION),
                )?
                // TODO: add support for multiple entity managers
                .set_arguments(PhpArray::list([Value::from(IteratorArgument::new(
                    PhpArray::list([Value::from(Reference::new("doctrine"))]),
                ))]))
                .add_tag(HYDRATION_EXTENSION_TAG, PhpArray::new());
        }

        if container.has_definition("test.client") {
            container
                .get_definition("ux.live_component.event_subscriber")?
                .set_argument(1, Value::Bool(true));
        }
        Ok(())
    }
}
