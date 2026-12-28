//! Port of `Symfony\UX\LiveComponent\EventListener\InterceptChildComponentRenderSubscriber`.
//!
//! Internal: when a parent live component re-renders, a child that
//! the frontend already has (its fingerprint is in the parent's
//! `children_fingerprints`) renders through the
//! `ChildComponentPartialRenderer`, not in full.
//!
//! Upstream reads the id calculator and the partial renderer from its
//! service locator; the calculator is shared here, and the renderer,
//! bound to the thread that renders, comes from a
//! [`LiveServiceLocator`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/EventListener/InterceptChildComponentRenderSubscriber.php
#![expect(
    clippy::disallowed_types,
    reason = "the id calculator and the service locator are shared with the container (Arc), as PHP shares them"
)]

use std::fmt;
use std::sync::Arc;

use php_value::ops::to_string;
use php_value::{Key, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_ux_twig_component::event::pre_create_for_render_event::PreCreateForRenderEvent;
use twig::Error;

use crate::service_locator::LiveServiceLocator;
use crate::util::live_component_stack::LiveComponentStack;
use crate::util::live_controller_attributes_creator::KEY_PROP_NAME;

/// The class.
pub const CLASS: &str =
    "Symfony\\UX\\LiveComponent\\EventListener\\InterceptChildComponentRenderSubscriber";

/// `CHILDREN_FINGERPRINTS_METADATA_KEY`.
pub const CHILDREN_FINGERPRINTS_METADATA_KEY: &str = "children_fingerprints";

/// `class InterceptChildComponentRenderSubscriber`.
pub struct InterceptChildComponentRenderSubscriber {
    component_stack: LiveComponentStack,
    container: Arc<dyn LiveServiceLocator>,
}

impl fmt::Debug for InterceptChildComponentRenderSubscriber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InterceptChildComponentRenderSubscriber")
            .finish_non_exhaustive()
    }
}

/// `(string) $value`.
fn text(value: &Value) -> Result<String, Error> {
    Ok(to_string(value)
        .map_err(Error::from)?
        .to_string_lossy()
        .into_owned())
}

/// `$array[$key]` of a child's fingerprint entry, as a string.
fn entry(fingerprint: &Value, key: &str) -> Result<String, Error> {
    match fingerprint {
        Value::Array(array) => text(&array.get(&Key::from(key)).cloned().unwrap_or_default()),
        _ => Ok(String::new()),
    }
}

impl InterceptChildComponentRenderSubscriber {
    /// `new InterceptChildComponentRenderSubscriber($componentStack,
    /// $container)`: the id calculator and the partial renderer come
    /// from `container`.
    #[must_use]
    pub fn new(
        component_stack: LiveComponentStack,
        container: Arc<dyn LiveServiceLocator>,
    ) -> Self {
        Self {
            component_stack,
            container,
        }
    }

    /// `preComponentCreated($event)`.
    ///
    /// # Errors
    ///
    /// What the id calculator and the partial renderer throw.
    pub fn pre_component_created(&self, event: &mut PreCreateForRenderEvent) -> Result<(), Error> {
        // only live components have a fingerprint to compare
        if !self
            .container
            .component_factory()?
            .metadata_for(event.name())?
            .get("live", Value::Bool(false))
            .is_truthy()
        {
            return Ok(());
        }

        // if there is already a component, that's a parent. Else, this is not a child.
        let Some(parent_component) = self.component_stack.current_live_component()? else {
            return Ok(());
        };

        if !parent_component.has_extra_metadata(CHILDREN_FINGERPRINTS_METADATA_KEY.as_bytes())? {
            return Ok(());
        }

        let child_fingerprints =
            parent_component.extra_metadata(CHILDREN_FINGERPRINTS_METADATA_KEY.as_bytes())?;

        // no child of this parent can match, no need to compute an id
        if !child_fingerprints.is_truthy() {
            return Ok(());
        }

        // get the deterministic id for this child, but without incrementing the counter yet
        let explicit_id = event
            .input_props()
            .get(&Key::from("id"))
            .filter(|id| !id.is_null());
        let has_explicit_id = explicit_id.is_some();
        let deterministic_id = if let Some(id) = explicit_id {
            text(id)?
        } else {
            let key = match event.input_props().get(&Key::from(KEY_PROP_NAME)) {
                None | Some(Value::Null) => None,
                Some(key) => Some(text(key)?),
            };
            self.container
                .deterministic_id_calculator()?
                .calculate_deterministic_id(false, key.as_deref())
                .map_err(Error::from)?
        };

        let fingerprint = match &child_fingerprints {
            Value::Array(fingerprints) => fingerprints
                .get(&Key::from(deterministic_id.as_str()))
                .filter(|value| !value.is_null())
                .cloned(),
            _ => None,
        };
        let Some(fingerprint) = fingerprint else {
            // child fingerprint wasn't set, it is likely a new child, allow it to render fully
            return Ok(());
        };

        // increment the internal counter now to keep "counter" consistency if we're
        // in a loop of children being rendered on the same line
        // we need to do this because this component will *not* ever hit
        // AddLiveAttributesSubscriber where the counter is normally incremented
        let calculator = self.container.deterministic_id_calculator()?;
        if has_explicit_id {
            calculator
                .calculate_deterministic_id(true, None)
                .map_err(Error::from)?;
        } else {
            calculator
                .increment_last_calculated_id()
                .map_err(Error::from)?;
        }

        let rendered = self
            .container
            .child_component_partial_renderer()?
            .render_child_component(
                &deterministic_id,
                &entry(&fingerprint, "fingerprint")?,
                &entry(&fingerprint, "tag")?,
                &String::from_utf8_lossy(event.name()),
                event.input_props().clone(),
            )?;

        event.set_rendered_string(rendered);

        Ok(())
    }

    /// `getSubscribedServices()`.
    #[must_use]
    pub const fn get_subscribed_services() -> [&'static str; 3] {
        [
            "Symfony\\UX\\TwigComponent\\ComponentFactory",
            "Symfony\\UX\\LiveComponent\\Twig\\DeterministicTwigIdCalculator",
            "Symfony\\UX\\LiveComponent\\Util\\ChildComponentPartialRenderer",
        ]
    }

    /// `getSubscribedEvents()`.
    #[must_use]
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            PreCreateForRenderEvent::CLASS,
            Subscription::Method("preComponentCreated"),
        )]
    }
}

/// The `TypeError` of a listener method called with another event.
fn type_error(method: &str, class: &str) -> Throwable {
    format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}").into()
}

impl Callable for InterceptChildComponentRenderSubscriber {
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
            "preComponentCreated" => {
                let event = event
                    .downcast_mut::<PreCreateForRenderEvent>()
                    .ok_or_else(|| type_error(method, PreCreateForRenderEvent::CLASS))?;
                self.pre_component_created(event).map_err(Throwable::from)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for InterceptChildComponentRenderSubscriber {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
