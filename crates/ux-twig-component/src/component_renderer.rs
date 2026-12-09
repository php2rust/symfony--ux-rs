//! Port of `Symfony\UX\TwigComponent\ComponentRenderer`: renders a
//! mounted component with its template, and starts and finishes the
//! rendering of embedded components (`{% component %}` blocks).
//!
//! PHP keeps the Twig `Environment`; here it is given with each call.
//! PHP caches template class names (`$templateClasses`); twig-rs loads
//! templates by name, so `reset()` has nothing to clear.
//!
//! Upstream: symfony/ux-twig-component src/ComponentRenderer.php

use std::error::Error as StdError;

use php_value::value::new_object;
use php_value::{Key, PhpArray, Thrown, Value};
use symfony_event_dispatcher::EventDispatcherInterface;
use twig::{Environment, Error};

use crate::component_factory::ComponentFactory;
use crate::component_properties::ComponentProperties;
use crate::component_renderer_interface::ComponentRendererInterface;
use crate::component_stack::ComponentStack;
use crate::computed_properties_proxy::ComputedPropertiesProxy;
use crate::event::post_render_event::PostRenderEvent;
use crate::event::pre_create_for_render_event::PreCreateForRenderEvent;
use crate::event::pre_render_event::{EMBEDDED, PreRenderEvent};
use crate::mounted_component::MountedComponentHandle;

/// `ComponentRenderer`.
pub struct ComponentRenderer {
    dispatcher: Box<dyn EventDispatcherInterface>,
    factory: ComponentFactory,
    component_properties: ComponentProperties,
    component_stack: ComponentStack,
}

/// What a listener threw.
fn from_throwable(error: &(dyn StdError + Send + Sync + 'static)) -> Error {
    if let Some(error) = error.downcast_ref::<Error>() {
        return error.clone();
    }
    if let Some(thrown) = error.downcast_ref::<Thrown>() {
        return thrown.clone().into();
    }
    Error::exception("Exception", error.to_string())
}

/// `[...$a, ...$b]` into `a`: string keys replace, integer keys are
/// appended.
fn spread(a: &mut PhpArray, b: &PhpArray) {
    for (key, value) in b.iter() {
        match key {
            Key::Int(_) => {
                let _ = a.push(value.clone());
            }
            Key::Str(_) => a.insert(key.clone(), value.clone()),
        }
    }
}

impl ComponentRenderer {
    /// `new ComponentRenderer($twig, $dispatcher, $factory,
    /// $componentProperties, $componentStack)`.
    #[must_use]
    pub fn new(
        dispatcher: Box<dyn EventDispatcherInterface>,
        factory: ComponentFactory,
        component_properties: ComponentProperties,
        component_stack: ComponentStack,
    ) -> Self {
        Self {
            dispatcher,
            factory,
            component_properties,
            component_stack,
        }
    }

    /// The factory.
    #[must_use]
    pub const fn factory(&self) -> &ComponentFactory {
        &self.factory
    }

    /// The stack of the components being rendered.
    #[must_use]
    pub const fn component_stack(&self) -> &ComponentStack {
        &self.component_stack
    }

    fn dispatch(
        &self,
        event: &mut dyn symfony_event_dispatcher_contracts::EventObject,
    ) -> Result<(), Error> {
        self.dispatcher
            .dispatch(event, None)
            .map_err(|e| from_throwable(e.as_ref()))
    }

    /// `preCreateForRender($name, $props)`: allows the render process to
    /// be short-circuited.
    ///
    /// # Errors
    ///
    /// What a listener throws.
    pub fn pre_create_for_render(
        &self,
        name: &[u8],
        props: &PhpArray,
    ) -> Result<Option<Vec<u8>>, Error> {
        if !self
            .dispatcher
            .has_listeners(Some(PreCreateForRenderEvent::CLASS))
        {
            return Ok(None);
        }

        let mut event = PreCreateForRenderEvent::new(name, props.clone());
        self.dispatch(&mut event)?;

        Ok(event.rendered_string().map(<[u8]>::to_vec))
    }

    /// `render($mounted)`.
    ///
    /// # Errors
    ///
    /// What the listeners, the component and the template throw.
    pub fn render(
        &self,
        env: &Environment,
        mounted: &MountedComponentHandle,
    ) -> Result<Vec<u8>, Error> {
        self.component_stack.push(mounted.clone())?;

        let result = self
            .pre_render(mounted, &PhpArray::new())
            .and_then(|event| {
                let mut variables = event.variables().clone();
                // see ComponentNode. When rendering an individual embedded component,
                // *not* through its parent, we need to set the parent template.
                let template_index = event.template_index().filter(|&i| i != 0);
                if template_index.is_some() {
                    variables.insert(
                        "__parent__",
                        Value::String(event.parent_template_for_embedded().clone()),
                    );
                }

                env.load_template(event.template().as_bytes(), template_index)?
                    .render(env, variables)
            });

        // finally
        let mounted = self.component_stack.pop()?;
        if let Some(mounted) = mounted
            && self.dispatcher.has_listeners(Some(PostRenderEvent::CLASS))
        {
            self.dispatch(&mut PostRenderEvent::new(mounted))?;
        }

        result
    }

    /// `startEmbeddedComponentRender($name, $props, $context,
    /// $hostTemplateName, $index)`.
    ///
    /// # Errors
    ///
    /// What creating the component and the listeners throw.
    pub fn start_embedded_component_render(
        &self,
        name: &[u8],
        props: PhpArray,
        mut context: PhpArray,
        host_template_name: &[u8],
        index: i64,
    ) -> Result<PreRenderEvent, Error> {
        context.insert(EMBEDDED, Value::Bool(true));

        let mounted = self.factory.create(name, props)?;
        mounted.add_extra_metadata(b"hostTemplate", Value::String(host_template_name.into()))?;
        mounted.add_extra_metadata(b"embeddedTemplateIndex", Value::Int(index))?;

        self.component_stack.push(mounted.clone())?;

        self.pre_render(&mounted, &context)
    }

    /// `finishEmbeddedComponentRender()`.
    ///
    /// # Errors
    ///
    /// What a listener throws.
    pub fn finish_embedded_component_render(&self) -> Result<(), Error> {
        let mounted = self.component_stack.pop()?;

        if let Some(mounted) = mounted
            && self.dispatcher.has_listeners(Some(PostRenderEvent::CLASS))
        {
            self.dispatch(&mut PostRenderEvent::new(mounted))?;
        }

        Ok(())
    }

    fn pre_render(
        &self,
        mounted: &MountedComponentHandle,
        context: &PhpArray,
    ) -> Result<PreRenderEvent, Error> {
        let component = mounted.component().clone();
        let metadata = self.factory.metadata_for(mounted.name())?;

        let class_props = if metadata.is_anonymous() {
            PhpArray::new()
        } else {
            self.component_properties
                .get_properties(&component, metadata.is_public_props_exposed())?
        };

        // expose public properties and properties marked with ExposeInTemplate attribute
        let input_props = mounted.input_props()?.clone();
        let mut variables = context.clone();
        spread(&mut variables, &input_props);
        spread(&mut variables, &class_props);
        variables.insert(
            Key::from(metadata.attributes_var()),
            Value::Object(mounted.attributes().clone()),
        );

        let mut event = PreRenderEvent::new(mounted.clone(), metadata, PhpArray::new())?;
        if self.dispatcher.has_listeners(Some(PreRenderEvent::CLASS)) {
            event.set_variables(variables);
            self.dispatch(&mut event)?;
            variables = event.variables().clone();
        }

        // add the component as "this"
        variables.insert("this", Value::Object(component.clone()));
        variables.insert(
            "computed",
            Value::Object(new_object(ComputedPropertiesProxy::new(component))),
        );
        variables.insert("outerScope", Value::Array(context.clone()));
        // keep this line for BC break reasons
        variables.insert("__props", Value::Array(class_props.clone()));
        // add the context in a separate variable to keep track
        // of what is coming from outside the component, excluding props
        // as they override initial context values
        let mut outer_context = PhpArray::new();
        for (key, value) in context.iter() {
            if !input_props.contains_key(key) && !class_props.contains_key(key) {
                outer_context.insert(key.clone(), value.clone());
            }
        }
        variables.insert("__context", Value::Array(outer_context));

        event.set_variables(variables);
        Ok(event)
    }

    /// `reset()`. PHP clears its template class cache here; twig-rs loads
    /// templates by name, so this port keeps no such cache.
    #[expect(
        clippy::unused_self,
        reason = "keeps the ResetInterface method of the PHP class"
    )]
    pub const fn reset(&self) {}
}

impl ComponentRendererInterface for ComponentRenderer {
    fn create_and_render(
        &self,
        env: &Environment,
        name: &[u8],
        props: PhpArray,
    ) -> Result<Vec<u8>, Error> {
        if let Some(pre_rendered) = self
            .pre_create_for_render(name, &props)?
            .filter(|s| !s.is_empty() && s != b"0")
        {
            return Ok(pre_rendered);
        }

        self.render(env, &self.factory.create(name, props)?)
    }
}
