//! Port of `Symfony\UX\TwigComponent\Event\PostMountEvent`: dispatched
//! after a component is mounted; listeners may change the remaining data
//! and add extra metadata to the mounted component.
//!
//! Upstream: symfony/ux-twig-component src/Event/PostMountEvent.php

use php_value::{Key, Object, PhpArray, Value};
use symfony_event_dispatcher_contracts::{Event, EventObject};

use crate::component_metadata::ComponentMetadata;

/// `PostMountEvent`.
#[derive(Debug)]
pub struct PostMountEvent {
    event: Event,
    component: Object,
    data: PhpArray,
    metadata: Option<ComponentMetadata>,
    extra_metadata: PhpArray,
}

impl PostMountEvent {
    /// The PHP class name, the event's name.
    pub const CLASS: &'static str = "Symfony\\UX\\TwigComponent\\Event\\PostMountEvent";

    /// `new PostMountEvent($component, $data, $metadata, $extraMetadata)`.
    #[must_use]
    pub fn new(
        component: Object,
        data: PhpArray,
        metadata: Option<ComponentMetadata>,
        extra_metadata: PhpArray,
    ) -> Self {
        Self {
            event: Event::new(),
            component,
            data,
            metadata,
            extra_metadata,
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

    /// `setData($data)`.
    pub fn set_data(&mut self, data: PhpArray) {
        self.data = data;
    }

    /// `getMetadata()`.
    #[must_use]
    pub const fn metadata(&self) -> Option<&ComponentMetadata> {
        self.metadata.as_ref()
    }

    /// `getExtraMetadata()`.
    #[must_use]
    pub const fn extra_metadata(&self) -> &PhpArray {
        &self.extra_metadata
    }

    /// `addExtraMetadata($key, $value)`.
    pub fn add_extra_metadata(&mut self, key: &[u8], value: Value) {
        self.extra_metadata.insert(Key::from_bytes(key), value);
    }

    /// `removeExtraMetadata($key)`.
    pub fn remove_extra_metadata(&mut self, key: &[u8]) {
        self.extra_metadata.remove(&Key::from_bytes(key));
    }

    /// The data and the extra metadata, taken out of the event.
    #[must_use]
    pub fn into_parts(self) -> (PhpArray, PhpArray) {
        (self.data, self.extra_metadata)
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.event.stop_propagation();
    }
}

impl EventObject for PostMountEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }
}
