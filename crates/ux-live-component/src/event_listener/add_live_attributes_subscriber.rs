//! Port of `Symfony\UX\LiveComponent\EventListener\AddLiveAttributesSubscriber`
//! (internal): adds the live controller's attributes to a live
//! component's root element.
//!
//! Upstream reads `LiveControllerAttributesCreator` from its service
//! locator; here it is a [`LiveServiceLocator`], for the
//! thread that renders.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/EventListener/AddLiveAttributesSubscriber.php
#![expect(
    clippy::disallowed_types,
    reason = "the service locator is shared with the container (Arc), as PHP shares it"
)]

use std::fmt;
use std::sync::Arc;

use php_value::value::new_object;
use php_value::{Key, PhpString, Value, ops};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::component_stack::ComponentStack;
use symfony_ux_twig_component::event::pre_render_event::PreRenderEvent;
use symfony_ux_twig_component::mounted_component::MountedComponent;
use twig::Error;
use twig::runtime::escaper::EscaperRuntime;

use crate::service_locator::LiveServiceLocator;
use crate::twig::template_map::TemplateMap;
use crate::util::live_controller_attributes_creator::KEY_PROP_NAME;

/// The class.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\EventListener\\AddLiveAttributesSubscriber";

/// `final class AddLiveAttributesSubscriber`.
pub struct AddLiveAttributesSubscriber {
    component_stack: ComponentStack,
    template_map: TemplateMap,
    escaper: EscaperRuntime,
    container: Arc<dyn LiveServiceLocator>,
}

impl fmt::Debug for AddLiveAttributesSubscriber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddLiveAttributesSubscriber")
            .finish_non_exhaustive()
    }
}

/// `$value` as a string, for `TemplateMap::resolve()` and the template
/// index.
fn text(value: &Value) -> Result<String, Error> {
    Ok(ops::to_string(value)
        .map_err(Error::from)?
        .to_string_lossy()
        .into_owned())
}

impl AddLiveAttributesSubscriber {
    /// `new AddLiveAttributesSubscriber($componentStack, $templateMap,
    /// $twig, $container)`: the escaper is the Twig environment's
    /// `EscaperRuntime`.
    #[must_use]
    pub fn new(
        component_stack: ComponentStack,
        template_map: TemplateMap,
        escaper: EscaperRuntime,
        container: Arc<dyn LiveServiceLocator>,
    ) -> Self {
        Self {
            component_stack,
            template_map,
            escaper,
            container,
        }
    }

    /// `onPreRender($event)`.
    ///
    /// # Errors
    ///
    /// What the attributes creator and the template map throw.
    pub fn on_pre_render(&self, event: &mut PreRenderEvent) -> Result<(), Error> {
        if !event.metadata().get("live", Value::Bool(false)).is_truthy() {
            // not a live component, skip
            return Ok(());
        }

        let metadata = event.metadata().clone();
        let mut attributes = self.get_live_attributes(event.mounted_component(), &metadata)?;
        let mut variables = event.variables().clone();
        let attributes_key = Key::from(metadata.attributes_var());

        // the original ComponentAttributes have already been processed and set
        // onto the variables. So, we manually merge our new attributes in and
        // override that variable.
        if let Some(Value::Object(object)) = variables.get(&attributes_key)
            && let Some(original) = object.downcast_ref::<ComponentAttributes>()
        {
            let original_attributes = original.all();
            // merge with existing attributes if available
            attributes = attributes.defaults(&Value::Array(original_attributes.clone()))?;

            let host_template = original_attributes.get(&Key::from("data-host-template"));
            let index = original_attributes.get(&Key::from("data-embedded-template-index"));
            if let (Some(host_template), Some(index)) = (host_template, index)
                && !host_template.is_null()
                && !index.is_null()
            {
                // This component is an embedded component, that's being re-rendered.
                // We'll change the template that will be used to render it to
                // the embedded template so that the blocks from that template
                // will be used, if any, instead of the originals.
                let template = self
                    .template_map
                    .resolve(&text(host_template)?)
                    .map_err(Error::from)?;
                let index = ops::to_int(index);
                event.set_template(PhpString::from(template.as_str()), Some(index));
            }
        }

        // "key" is a special attribute: don't actually render it
        // this is used inside LiveControllerAttributesCreator
        attributes = attributes.without(&[KEY_PROP_NAME.as_bytes()]);

        variables.insert(attributes_key, Value::Object(new_object(attributes)));
        event.set_variables(variables);

        Ok(())
    }

    /// `getSubscribedEvents()`.
    #[must_use]
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(PreRenderEvent::CLASS, Subscription::Method("onPreRender"))]
    }

    /// `getLiveAttributes($mounted, $metadata)`.
    fn get_live_attributes(
        &self,
        mounted: &MountedComponent,
        metadata: &ComponentMetadata,
    ) -> Result<ComponentAttributes, Error> {
        let attributes_collection = self
            .container
            .attributes_creator()?
            .attributes_for_rendering(
                mounted,
                metadata,
                self.component_stack.has_parent_component()?,
                None,
            )?;

        Ok(ComponentAttributes::new(
            attributes_collection.to_array().map_err(Error::from)?,
            self.escaper.clone(),
        ))
    }
}

/// The `TypeError` of a listener method called with another event.
fn type_error(method: &str, class: &str) -> Throwable {
    format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}").into()
}

impl Callable for AddLiveAttributesSubscriber {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match method {
            "onPreRender" => {
                let event = event
                    .downcast_mut::<PreRenderEvent>()
                    .ok_or_else(|| type_error(method, PreRenderEvent::CLASS))?;
                self.on_pre_render(event).map_err(Throwable::from)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for AddLiveAttributesSubscriber {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
