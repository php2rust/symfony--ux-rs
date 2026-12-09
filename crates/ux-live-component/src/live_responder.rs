//! Port of `Symfony\UX\LiveComponent\LiveResponder`: the events to emit
//! and the browser events to dispatch after a live action.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/LiveResponder.php

use php_value::{PhpArray, Value};

/// `final class LiveResponder`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LiveResponder {
    events_to_emit: Vec<PhpArray>,
    browser_events_to_dispatch: Vec<PhpArray>,
}

impl LiveResponder {
    /// `new LiveResponder()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `emit($eventName, $data, $componentName)`.
    pub fn emit(&mut self, event_name: &str, data: PhpArray, component_name: Option<&str>) {
        self.push_event(event_name, data, Value::Null, component_name);
    }

    /// `emitUp($eventName, $data, $componentName)`.
    pub fn emit_up(&mut self, event_name: &str, data: PhpArray, component_name: Option<&str>) {
        self.push_event(event_name, data, Value::from("up"), component_name);
    }

    /// `emitSelf($eventName, $data)`.
    pub fn emit_self(&mut self, event_name: &str, data: PhpArray) {
        self.push_event(event_name, data, Value::from("self"), None);
    }

    /// `dispatchBrowserEvent($event, $payload)`.
    pub fn dispatch_browser_event(&mut self, event: &str, payload: PhpArray) {
        let mut entry = PhpArray::new();
        entry.insert("event", Value::from(event));
        entry.insert("payload", Value::Array(payload));
        self.browser_events_to_dispatch.push(entry);
    }

    /// `getEventsToEmit()`.
    #[must_use]
    pub fn get_events_to_emit(&self) -> PhpArray {
        PhpArray::list(self.events_to_emit.iter().cloned().map(Value::Array))
    }

    /// `getBrowserEventsToDispatch()`.
    #[must_use]
    pub fn get_browser_events_to_dispatch(&self) -> PhpArray {
        PhpArray::list(
            self.browser_events_to_dispatch
                .iter()
                .cloned()
                .map(Value::Array),
        )
    }

    /// `reset()`.
    pub fn reset(&mut self) {
        self.events_to_emit.clear();
        self.browser_events_to_dispatch.clear();
    }

    fn push_event(
        &mut self,
        event_name: &str,
        data: PhpArray,
        target: Value,
        component_name: Option<&str>,
    ) {
        let mut entry = PhpArray::new();
        entry.insert("event", Value::from(event_name));
        entry.insert("data", Value::Array(data));
        entry.insert("target", target);
        entry.insert(
            "componentName",
            component_name.map_or(Value::Null, Value::from),
        );
        self.events_to_emit.push(entry);
    }
}
