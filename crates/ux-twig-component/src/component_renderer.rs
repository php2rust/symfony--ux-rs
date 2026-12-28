//! Port of `Symfony\UX\TwigComponent\ComponentRenderer`: renders a
//! mounted component with its template, and starts and finishes the
//! rendering of embedded components (`{% component %}` blocks).
//!
//! PHP keeps the Twig `Environment`; here it is given with each call.
//! PHP caches template class names and the parents of embedded templates
//! (`$templateClasses`, `$parentTemplates`); twig-rs loads templates by
//! name, so `reset()` has only the stack to clear, and `__parent__` is the
//! name of the template.
//!
//! Upstream: symfony/ux-twig-component src/ComponentRenderer.php

use std::error::Error as StdError;

use php_value::value::new_object;
use php_value::{Key, PhpArray, Thrown, Value};
use symfony_event_dispatcher::EventDispatcherInterface;
use twig::{Environment, Error};

use crate::block_stack::BlockStack;
use crate::component_factory::{ComponentFactory, ListenerSubject};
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
        if !self.factory.has_listeners_for(
            PreCreateForRenderEvent::CLASS,
            ListenerSubject::Name(name),
            props,
        )? {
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
        let event = self.push_and_pre_render(mounted, PhpArray::new(), false)?;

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

        let result = env
            .load_template(event.template().as_bytes(), template_index)
            .and_then(|template| template.render(env, variables));

        // finally
        self.finish_embedded_component_render()?;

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

        self.push_and_pre_render(&mounted, context, true)
    }

    /// `finishEmbeddedComponentRender()`.
    ///
    /// # Errors
    ///
    /// What a listener throws.
    pub fn finish_embedded_component_render(&self) -> Result<(), Error> {
        let mounted = self.component_stack.pop()?;

        if let Some(mounted) = mounted
            && self.factory.has_listeners_for(
                PostRenderEvent::CLASS,
                ListenerSubject::Name(mounted.name()),
                mounted.input_props()?,
            )?
        {
            self.dispatch(&mut PostRenderEvent::new(mounted))?;
        }

        Ok(())
    }

    fn push_and_pre_render(
        &self,
        mounted: &MountedComponentHandle,
        context: PhpArray,
        embedded: bool,
    ) -> Result<PreRenderEvent, Error> {
        self.component_stack.push(mounted.clone())?;

        let event = self.pre_render(mounted, context, embedded);
        if event.is_err() {
            self.component_stack.pop()?;
        }
        event
    }

    fn pre_render(
        &self,
        mounted: &MountedComponentHandle,
        mut context: PhpArray,
        embedded: bool,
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
        let mut variables = PhpArray::new();
        spread(&mut variables, &context);
        spread(&mut variables, &input_props);
        spread(&mut variables, &class_props);
        variables.insert(
            Key::from(metadata.attributes_var()),
            Value::Object(mounted.attributes().clone()),
        );

        let has_listeners = self.factory.has_listeners_for(
            PreRenderEvent::CLASS,
            ListenerSubject::Metadata(&metadata),
            &input_props,
        )?;
        let mut event = PreRenderEvent::new(mounted.clone(), metadata, PhpArray::new())?;
        if has_listeners {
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
        for name in input_props.keys().chain(class_props.keys()) {
            context.remove(name);
        }
        variables.insert("__context", Value::Array(context));

        if embedded {
            // Used by the "extends" of the embedded template
            variables.insert("__parent__", Value::String(event.template().clone()));
            if variables
                .get(&Key::from("outerBlocks"))
                .is_none_or(Value::is_null)
            {
                variables.insert("outerBlocks", Value::Object(new_object(BlockStack::new())));
            }
        }

        event.set_variables(variables);
        Ok(event)
    }

    /// `reset()`: empties the stack, which a failed render leaves with the
    /// components it was in.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn reset(&self) -> Result<(), Error> {
        self.component_stack.reset()
    }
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
