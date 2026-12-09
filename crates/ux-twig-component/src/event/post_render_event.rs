//! Port of `Symfony\UX\TwigComponent\Event\PostRenderEvent`: dispatched
//! after a component is rendered.
//!
//! Upstream: symfony/ux-twig-component src/Event/PostRenderEvent.php

use symfony_event_dispatcher_contracts::{Event, EventObject};

use crate::mounted_component::MountedComponentHandle;

/// `PostRenderEvent`.
#[derive(Debug, Clone)]
pub struct PostRenderEvent {
    event: Event,
    mounted: MountedComponentHandle,
}

impl PostRenderEvent {
    /// The PHP class name, the event's name.
    pub const CLASS: &'static str = "Symfony\\UX\\TwigComponent\\Event\\PostRenderEvent";

    /// `new PostRenderEvent($mounted)`.
    #[must_use]
    pub fn new(mounted: MountedComponentHandle) -> Self {
        Self {
            event: Event::new(),
            mounted,
        }
    }

    /// `getMountedComponent()`.
    #[must_use]
    pub const fn mounted_component(&self) -> &MountedComponentHandle {
        &self.mounted
    }
}

impl EventObject for PostRenderEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }
}
