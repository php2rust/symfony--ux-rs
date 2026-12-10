//! Port of `Symfony\UX\LiveComponent\DependencyInjection\Compiler\LiveComponentPass`.
//!
//! Gives `debug:live-component` the classes of the live components.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/DependencyInjection/Compiler/LiveComponentPass.php

use php_value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::first_tag;

/// `final class LiveComponentPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LiveComponentPass;

impl LiveComponentPass {
    /// `LiveComponentPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\UX\\LiveComponent\\DependencyInjection\\Compiler\\LiveComponentPass";

    /// `new LiveComponentPass()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for LiveComponentPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// `process($container)`.
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let mut live_component_list = PhpArray::new();
        for (id, tags) in container
            .find_tagged_service_ids("twig.component", false)?
            .iter()
        {
            if !first_tag(tags, "live").is_some_and(|live| live.is_truthy()) {
                continue;
            }

            let class_name = container.find_definition(id)?.class().unwrap_or_default();
            live_component_list.insert(Key::from(class_name.as_str()), Value::from(class_name));
        }

        container
            .find_definition("ux.live_component.command.debug")?
            .set_argument(1, Value::Array(live_component_list));
        Ok(())
    }
}
