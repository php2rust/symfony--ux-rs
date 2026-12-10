//! Port of `Symfony\UX\LiveComponent\EventListener\DataModelPropsSubscriber`
//! (internal): the `data-model` (or `dataModel`) attribute of a child
//! component sets the child's props from its parent live component.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/EventListener/DataModelPropsSubscriber.php

use std::fmt;

use php_value::ops::to_string;
use php_value::{Key, Thrown, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_property_access::{PathArg, PropertyAccessorInterface};
use symfony_ux_twig_component::event::pre_mount_event::PreMountEvent;

use crate::util::live_component_stack::LiveComponentStack;
use crate::util::model_binding_parser::ModelBindingParser;

/// The class.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\EventListener\\DataModelPropsSubscriber";

/// `final class DataModelPropsSubscriber`.
pub struct DataModelPropsSubscriber {
    component_stack: LiveComponentStack,
    property_accessor: Box<dyn PropertyAccessorInterface + Send + Sync>,
    model_binding_parser: ModelBindingParser,
}

impl fmt::Debug for DataModelPropsSubscriber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataModelPropsSubscriber")
            .finish_non_exhaustive()
    }
}

impl DataModelPropsSubscriber {
    /// `new DataModelPropsSubscriber($componentStack, $propertyAccessor)`.
    #[must_use]
    pub fn new(
        component_stack: LiveComponentStack,
        property_accessor: Box<dyn PropertyAccessorInterface + Send + Sync>,
    ) -> Self {
        Self {
            component_stack,
            property_accessor,
            model_binding_parser: ModelBindingParser,
        }
    }

    /// `onPreMount($event)`.
    ///
    /// # Errors
    ///
    /// Upstream's `LogicException` for `data-model` outside of a parent
    /// live component, and what the binding parser and the property
    /// accessor throw.
    pub fn on_pre_mount(&self, event: &mut PreMountEvent) -> Result<(), Thrown> {
        let mut data = event.data().clone();
        let data_model_key = Key::from("data-model");
        let camel_key = Key::from("dataModel");
        if !data.contains_key(&data_model_key) && !data.contains_key(&camel_key) {
            return Ok(());
        }

        let data_model = match data.get(&data_model_key) {
            Some(value) if !value.is_null() => value.clone(),
            _ => data.get(&camel_key).cloned().unwrap_or_default(),
        };
        let model_string = to_string(&data_model)?.to_string_lossy().into_owned();
        let bindings = self.model_binding_parser.parse(&model_string)?;

        if bindings.is_empty() {
            return Ok(());
        }

        // normalize dataModel to a data-model HTML attribute
        data.remove(&camel_key);
        data.insert(data_model_key, data_model);

        // find the first parent of the component about to be rendered that is a Live Component
        // only those can have properties controlled via the data-model attribute
        let parent_mounted_component = self
            .component_stack
            .current_live_component()
            .map_err(|e| Thrown::new(e.class(), e.message(), 0))?;
        let Some(parent_mounted_component) = parent_mounted_component else {
            return Err(Thrown::new(
                "LogicException",
                "You can only pass \"data-model\" when rendering a component when you're rendering inside of a parent component.",
                0,
            ));
        };

        let parent = Value::Object(parent_mounted_component.component().clone());
        for binding in bindings {
            let value = self
                .property_accessor
                .get_value(&parent, PathArg::String(&binding.parent))
                .map_err(|e| e.to_thrown())?;
            data.insert(Key::from(binding.child.as_str()), value);
        }

        event.set_data(data);

        Ok(())
    }

    /// `getSubscribedEvents()`.
    #[must_use]
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(PreMountEvent::CLASS, Subscription::Method("onPreMount"))]
    }
}

/// The `TypeError` of a listener method called with another event.
fn type_error(method: &str, class: &str) -> Throwable {
    format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}").into()
}

impl Callable for DataModelPropsSubscriber {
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
            "onPreMount" => {
                let event = event
                    .downcast_mut::<PreMountEvent>()
                    .ok_or_else(|| type_error(method, PreMountEvent::CLASS))?;
                self.on_pre_mount(event).map_err(Throwable::from)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for DataModelPropsSubscriber {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
