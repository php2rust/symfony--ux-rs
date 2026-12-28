//! Port of `Symfony\UX\LiveComponent\DependencyInjection\Compiler\LiveComponentPass`.
//!
//! Gives `debug:live-component` and the metadata cache warmer the classes
//! of the live components, and the metadata factory their hook methods.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/DependencyInjection/Compiler/LiveComponentPass.php

use php_value::reflection::MethodInfo;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::first_tag;
use crate::attribute::LiveComponentClass;
use crate::attribute::as_live_component::AsLiveComponent;
use crate::metadata::live_component_metadata_factory::live_component_class;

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

/// The methods of a live component class, by kind.
fn hook_methods(class: &LiveComponentClass) -> PhpArray {
    let names = |methods: Vec<&MethodInfo>| {
        Value::Array(PhpArray::list(
            methods
                .into_iter()
                .map(|method| Value::from(method.name.as_str())),
        ))
    };
    php_array![
        "pre_dehydrate" => names(AsLiveComponent::pre_dehydrate_methods(class)),
        "post_hydrate" => names(AsLiveComponent::post_hydrate_methods(class)),
        "pre_re_render" => names(AsLiveComponent::pre_re_render_methods(class)),
        "actions" => Value::Array(PhpArray::list(
            AsLiveComponent::live_actions(class)
                .iter()
                .map(|name| Value::from(name.as_str())),
        )),
        "listeners" => Value::Array(PhpArray::list(
            AsLiveComponent::live_listeners(class)
                .into_iter()
                .map(Value::Array),
        )),
    ]
}

impl CompilerPassInterface for LiveComponentPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// `process($container)`.
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let mut live_component_list = PhpArray::new();
        let mut hook_methods_by_class = PhpArray::new();
        for (id, tags) in container
            .find_tagged_service_ids("twig.component", false)?
            .iter()
        {
            if !first_tag(tags, "live").is_some_and(|live| live.is_truthy()) {
                continue;
            }

            let class_name = container.find_definition(id)?.class().unwrap_or_default();
            let key = Key::from(class_name.as_str());
            // a class that is not declared to the port has no list: the
            // factory then looks for its methods
            if hook_methods_by_class.get(&key).is_none()
                && let Some(class) = live_component_class(&class_name)
            {
                hook_methods_by_class.insert(key.clone(), Value::Array(hook_methods(&class)));
            }
            live_component_list.insert(key, Value::from(class_name));
        }

        container
            .find_definition("ux.live_component.metadata_factory")?
            .set_argument(4, Value::Array(hook_methods_by_class));

        let classes = PhpArray::list(live_component_list.values().cloned());
        container
            .find_definition("ux.live_component.command.debug")?
            .set_argument(1, Value::Array(live_component_list));

        container
            .find_definition("ux.live_component.metadata_cache_warmer")?
            .set_argument(1, Value::Array(classes));
        Ok(())
    }
}
