//! Port of `Symfony\UX\TwigComponent\Event\PreMountEvent`: dispatched
//! before a component is mounted; listeners may change the data.
//!
//! Upstream: symfony/ux-twig-component src/Event/PreMountEvent.php

use php_value::{Object, PhpArray};
use symfony_event_dispatcher_contracts::{Event, EventObject};

use crate::component_metadata::ComponentMetadata;

/// `PreMountEvent`.
#[derive(Debug)]
pub struct PreMountEvent {
    event: Event,
    component: Object,
    data: PhpArray,
    metadata: ComponentMetadata,
}

impl PreMountEvent {
    /// The PHP class name, the event's name.
    pub const CLASS: &'static str = "Symfony\\UX\\TwigComponent\\Event\\PreMountEvent";

    /// `new PreMountEvent($component, $data, $metadata)`.
    #[must_use]
    pub fn new(component: Object, data: PhpArray, metadata: ComponentMetadata) -> Self {
        Self {
            event: Event::new(),
            component,
            data,
            metadata,
        }
    }

    /// `getComponent()`.
    #[must_use]
    pub const fn component(&self) -> &Object {
        &self.component
    }

    /// `getData()`.
    #[must_use]
    pub const fn data(&self) -> &PhpArray {
        &self.data
    }

    /// `getData()`, taken out of the event.
    #[must_use]
    pub fn into_data(self) -> PhpArray {
        self.data
    }

    /// `setData($data)`.
    pub fn set_data(&mut self, data: PhpArray) {
        self.data = data;
    }

    /// `getMetadata()`.
    #[must_use]
    pub const fn metadata(&self) -> &ComponentMetadata {
        &self.metadata
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.event.stop_propagation();
    }
}

impl EventObject for PreMountEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }
}
