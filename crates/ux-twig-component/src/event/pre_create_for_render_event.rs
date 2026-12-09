//! Port of `Symfony\UX\TwigComponent\Event\PreCreateForRenderEvent`:
//! dispatched before a component is created for rendering; a listener
//! may give the rendered string and skip the rendering.
//!
//! Upstream: symfony/ux-twig-component src/Event/PreCreateForRenderEvent.php

use php_value::PhpArray;
use symfony_event_dispatcher_contracts::{Event, EventObject};

/// `PreCreateForRenderEvent`.
#[derive(Debug)]
pub struct PreCreateForRenderEvent {
    event: Event,
    rendered_string: Option<Vec<u8>>,
    name: Vec<u8>,
    input_props: PhpArray,
}

impl PreCreateForRenderEvent {
    /// The PHP class name, the event's name.
    pub const CLASS: &'static str = "Symfony\\UX\\TwigComponent\\Event\\PreCreateForRenderEvent";

    /// `new PreCreateForRenderEvent($name, $inputProps)`.
    #[must_use]
    pub fn new(name: &[u8], input_props: PhpArray) -> Self {
        Self {
            event: Event::new(),
            rendered_string: None,
            name: name.to_vec(),
            input_props,
        }
    }

    /// `getName()`.
    #[must_use]
    pub fn name(&self) -> &[u8] {
        &self.name
    }

    /// `getInputProps()`: the data passed to create the component.
    #[must_use]
    pub const fn input_props(&self) -> &PhpArray {
        &self.input_props
    }

    /// `setRenderedString($renderedString)`: also stops the propagation.
    pub fn set_rendered_string(&mut self, rendered_string: Vec<u8>) {
        self.rendered_string = Some(rendered_string);

        self.event.stop_propagation();
    }

    /// `getRenderedString()`.
    #[must_use]
    pub fn rendered_string(&self) -> Option<&[u8]> {
        self.rendered_string.as_deref()
    }
}

impl EventObject for PreCreateForRenderEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }
}
