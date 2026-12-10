//! Port of `Symfony\UX\LiveComponent\EventListener\RequestInitializeSubscriber`:
//! after a live component is mounted, its `url` live props take the
//! values of the main request's URL.
//!
//! The metadata factory and the props extractor are bound to the thread
//! that renders: they come from a [`LiveServiceLocator`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/EventListener/RequestInitializeSubscriber.php
#![expect(
    clippy::disallowed_types,
    reason = "the service locator is shared with the container (Arc), as PHP shares it"
)]

use std::fmt;
use std::sync::Arc;

use php_value::{Thrown, Value, ops};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_property_access::exception::Class as AccessClass;
use symfony_property_access::{PathArg, PropertyAccessorInterface};
use symfony_ux_twig_component::event::post_mount_event::PostMountEvent;
use twig::Error;

use crate::metadata::live_component_metadata_factory::Error as MetadataError;
use crate::service_locator::LiveServiceLocator;

/// The class.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\EventListener\\RequestInitializeSubscriber";

/// `class RequestInitializeSubscriber`.
pub struct RequestInitializeSubscriber {
    request_stack: RequestStack,
    container: Arc<dyn LiveServiceLocator>,
    property_accessor: Box<dyn PropertyAccessorInterface + Send + Sync>,
}

impl fmt::Debug for RequestInitializeSubscriber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestInitializeSubscriber")
            .finish_non_exhaustive()
    }
}

impl RequestInitializeSubscriber {
    /// `new RequestInitializeSubscriber($requestStack, $metadataFactory,
    /// $requestPropsExtractor, $propertyAccessor)`: the metadata factory
    /// and the extractor come from `container`.
    #[must_use]
    pub fn new(
        request_stack: RequestStack,
        container: Arc<dyn LiveServiceLocator>,
        property_accessor: Box<dyn PropertyAccessorInterface + Send + Sync>,
    ) -> Self {
        Self {
            request_stack,
            container,
            property_accessor,
        }
    }

    /// `getSubscribedEvents()`.
    #[must_use]
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            PostMountEvent::CLASS,
            Subscription::Prioritized("onPostMount", 256),
        )]
    }

    /// `onPostMount($event)`.
    ///
    /// # Errors
    ///
    /// What the metadata factory and the extractor throw; property access
    /// errors are ignored.
    pub fn on_post_mount(&self, event: &PostMountEvent) -> Result<(), Error> {
        let Some(component_metadata) = event.metadata() else {
            return Err(Thrown::new("Error", "Call to a member function get() on null", 0).into());
        };
        if !component_metadata
            .get("live", Value::Bool(false))
            .is_truthy()
        {
            // Not a live component
            return Ok(());
        }

        let Some(request) = self.request_stack.get_main_request() else {
            return Ok(());
        };

        let name = component_metadata.name()?;
        let metadata = self
            .container
            .metadata_factory()?
            .get_metadata(name.as_bytes())
            .map_err(|e| match e {
                MetadataError::Twig(e) => e,
                MetadataError::Thrown(e) => e.into(),
            })?;
        let component = event.component();
        if !metadata.has_query_string_bindings(component)? {
            return Ok(());
        }

        let extractor = self.container.request_props_extractor()?;
        let request_data =
            request.with(|request| extractor.extract(request, &metadata, component))?;

        let mut target = Value::Object(component.clone());
        for (name, value) in request_data.iter() {
            let name = name.to_value();
            let name = ops::to_string(&name)?.to_string_lossy().into_owned();
            match self.property_accessor.set_value(
                &mut target,
                PathArg::String(&name),
                value.clone(),
            ) {
                // what the component throws is not a PropertyAccess exception
                Err(e) if matches!(e.class, AccessClass::Php(_)) => {
                    return Err(e.to_thrown().into());
                }
                // Ignore errors
                Ok(()) | Err(_) => {}
            }
        }

        Ok(())
    }
}

/// The `TypeError` of a listener method called with another event.
fn type_error(method: &str, class: &str) -> Throwable {
    format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}").into()
}

impl Callable for RequestInitializeSubscriber {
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
            "onPostMount" => {
                let event = event
                    .downcast_mut::<PostMountEvent>()
                    .ok_or_else(|| type_error(method, PostMountEvent::CLASS))?;
                self.on_post_mount(event).map_err(Throwable::from)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for RequestInitializeSubscriber {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
