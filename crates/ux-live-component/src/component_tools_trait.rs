//! Port of `Symfony\UX\LiveComponent\ComponentToolsTrait`: a component's
//! shortcuts to emit events and dispatch browser events through the
//! `LiveResponder`.
//!
//! The trait's `$liveResponder` property is what
//! [`ComponentToolsTrait::live_responder`] gives: the container's
//! `setLiveResponder()` call (`#[Required]`) sets it on the component.
//!
//! Upstream: symfony/ux-live-component src/ComponentToolsTrait.php

use php_value::{Handle, PhpArray};

use crate::live_responder::LiveResponder;

/// `trait ComponentToolsTrait`.
pub trait ComponentToolsTrait {
    /// `$this->liveResponder`.
    fn live_responder(&self) -> Handle<LiveResponder>;

    /// `emit($eventName, $data, $componentName)`.
    fn emit(&self, event_name: &str, data: PhpArray, component_name: Option<&str>) {
        self.live_responder()
            .with_mut(|responder| responder.emit(event_name, data, component_name));
    }

    /// `emitUp($eventName, $data, $componentName)`.
    fn emit_up(&self, event_name: &str, data: PhpArray, component_name: Option<&str>) {
        self.live_responder()
            .with_mut(|responder| responder.emit_up(event_name, data, component_name));
    }

    /// `emitSelf($eventName, $data)`.
    fn emit_self(&self, event_name: &str, data: PhpArray) {
        self.live_responder()
            .with_mut(|responder| responder.emit_self(event_name, data));
    }

    /// `dispatchBrowserEvent($eventName, $payload)`.
    fn dispatch_browser_event(&self, event_name: &str, payload: PhpArray) {
        self.live_responder()
            .with_mut(|responder| responder.dispatch_browser_event(event_name, payload));
    }
}
