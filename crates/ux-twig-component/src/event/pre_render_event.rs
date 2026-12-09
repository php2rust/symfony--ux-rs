//! Port of `Symfony\UX\TwigComponent\Event\PreRenderEvent`: dispatched
//! before a component is rendered; listeners may change the template and
//! the variables.
//!
//! Upstream: symfony/ux-twig-component src/Event/PreRenderEvent.php

use php_value::reflection::engine;
use php_value::{Key, Object, PhpArray, PhpString, Value};
use symfony_event_dispatcher_contracts::{Event, EventObject};
use twig::Error;

use crate::component_metadata::ComponentMetadata;
use crate::mounted_component::MountedComponentHandle;

/// `PreRenderEvent::EMBEDDED`.
pub const EMBEDDED: &str = "__embedded";

/// `PreRenderEvent`.
#[derive(Debug, Clone)]
pub struct PreRenderEvent {
    event: Event,
    mounted: MountedComponentHandle,
    metadata: ComponentMetadata,
    variables: PhpArray,
    /// Only relevant when rendering a specific embedded component: the
    /// "component template" that the embedded component should extend.
    parent_template_for_embedded: PhpString,
    template: PhpString,
    template_index: Option<i64>,
}

/// `is_callable([$component, $method])` from outside the class.
fn is_callable(component: &Object, method: &str) -> bool {
    component.class_info().map_or_else(
        || {
            component
                .methods()
                .iter()
                .any(|m| m.eq_ignore_ascii_case(method))
        },
        |class| {
            class
                .get_method(method)
                .is_some_and(|m| m.visibility.as_str() == "public")
                || class.has_method("__call")
        },
    )
}

impl PreRenderEvent {
    /// The PHP class name, the event's name.
    pub const CLASS: &'static str = "Symfony\\UX\\TwigComponent\\Event\\PreRenderEvent";

    /// `new PreRenderEvent($mounted, $metadata, $variables)`: the template
    /// is the metadata's, or what its `template_from_method` returns.
    ///
    /// # Errors
    ///
    /// The `LogicException`s for a template method that is not callable
    /// or does not return a string; what the method throws.
    pub fn new(
        mounted: MountedComponentHandle,
        metadata: ComponentMetadata,
        variables: PhpArray,
    ) -> Result<Self, Error> {
        let mut template = metadata.template()?;

        if let Some(method) = metadata
            .template_from_method()
            .filter(|m| !m.is_empty() && m.as_bytes() != b"0")
        {
            let component = mounted.component();
            let method = String::from_utf8_lossy(method.as_bytes()).into_owned();

            if !is_callable(component, &method) {
                return Err(Error::exception(
                    "LogicException",
                    format!(
                        "The template method \"{method}\" does not exist or is not callable on component \"{}\".",
                        component.class()
                    ),
                ));
            }

            match engine::call(component, &method, &[])? {
                Value::String(s) => template = s,
                _ => {
                    return Err(Error::exception(
                        "LogicException",
                        format!(
                            "The template method \"{method}\" must return a string on component \"{}\".",
                            component.class()
                        ),
                    ));
                }
            }
        }

        Ok(Self {
            event: Event::new(),
            mounted,
            metadata,
            variables,
            parent_template_for_embedded: template.clone(),
            template,
            template_index: None,
        })
    }

    /// `isEmbedded()`.
    #[must_use]
    pub fn is_embedded(&self) -> bool {
        self.variables
            .get(&Key::from(EMBEDDED))
            .is_some_and(Value::is_truthy)
    }

    /// `getTemplate()`: the Twig template used for the component.
    #[must_use]
    pub const fn template(&self) -> &PhpString {
        &self.template
    }

    /// `setTemplate($template, $index)`: when no index is given (not an
    /// embedded component), the parent template changes too.
    pub fn set_template(&mut self, template: PhpString, index: Option<i64>) -> &mut Self {
        self.template = template.clone();
        self.template_index = index;
        // only if we are *not* targeting an embedded component, change the parent template
        if index.is_none() {
            self.parent_template_for_embedded = template;
        }

        self
    }

    /// `getTemplateIndex()`: the embedded template's index.
    #[must_use]
    pub const fn template_index(&self) -> Option<i64> {
        self.template_index
    }

    /// `getParentTemplateForEmbedded()`.
    #[must_use]
    pub const fn parent_template_for_embedded(&self) -> &PhpString {
        &self.parent_template_for_embedded
    }

    /// `getComponent()`.
    #[must_use]
    pub fn component(&self) -> &Object {
        self.mounted.component()
    }

    /// `getVariables()`: the variables of the component's template.
    #[must_use]
    pub const fn variables(&self) -> &PhpArray {
        &self.variables
    }

    /// `setVariables($variables)`.
    pub fn set_variables(&mut self, variables: PhpArray) -> &mut Self {
        self.variables = variables;

        self
    }

    /// `getMetadata()`.
    #[must_use]
    pub const fn metadata(&self) -> &ComponentMetadata {
        &self.metadata
    }

    /// `getMountedComponent()`.
    #[must_use]
    pub const fn mounted_component(&self) -> &MountedComponentHandle {
        &self.mounted
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.event.stop_propagation();
    }
}

impl EventObject for PreRenderEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }
}
