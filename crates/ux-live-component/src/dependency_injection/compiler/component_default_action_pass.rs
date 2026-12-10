//! Port of `Symfony\UX\LiveComponent\DependencyInjection\Compiler\ComponentDefaultActionPass`.
//!
//! Checks that each live component's class has its default action
//! method.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/DependencyInjection/Compiler/ComponentDefaultActionPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::first_tag;

/// `final class ComponentDefaultActionPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ComponentDefaultActionPass;

impl ComponentDefaultActionPass {
    /// `ComponentDefaultActionPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\UX\\LiveComponent\\DependencyInjection\\Compiler\\ComponentDefaultActionPass";

    /// `new ComponentDefaultActionPass()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

/// `new \LogicException($message)`.
fn logic_exception(message: String) -> Error {
    Error::new(ErrorKind::Other("LogicException".to_owned()), message)
}

impl CompilerPassInterface for ComponentDefaultActionPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// `process($container)`.
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let classes = container.class_registry();
        for (id, component) in container
            .find_tagged_service_ids("twig.component", false)?
            .iter()
        {
            if !first_tag(component, "live").is_some_and(|live| live.is_truthy()) {
                continue;
            }

            let Some(class) = container
                .get_definition(id)?
                .class()
                .filter(|class| !class.is_empty())
            else {
                return Err(logic_exception(format!(
                    "Live component service \"{id}\" must have a class."
                )));
            };

            let default_action = first_tag(component, "default_action")
                .and_then(|action| action.to_php_string())
                .map_or_else(
                    || "__invoke".to_owned(),
                    |action| action.to_string_lossy().into_owned(),
                );
            let default_action = default_action.trim_matches(|c| c == '(' || c == ')');

            // method_exists($class, $defaultAction)
            let exists = classes
                .class(&class)
                .is_some_and(|metadata| classes.find_method(&metadata, default_action).is_some());
            if !exists {
                return Err(logic_exception(format!(
                    "Live component \"{class}\" requires the default action method \"{default_action}\".{}",
                    if default_action == "__invoke" {
                        " Either add this method or use the DefaultActionTrait"
                    } else {
                        ""
                    }
                )));
            }
        }
        Ok(())
    }
}
