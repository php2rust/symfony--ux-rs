//! The `ux.live_component.live_responder` service, with the methods of
//! `LiveResponder` by name for a component that is a PHP object.
//!
//! Upstream: symfony/ux-live-component src/LiveResponder.php

#![expect(
    clippy::disallowed_types,
    reason = "services are shared between threads (Arc)"
)]

use std::sync::Arc;

use php_value::{Handle, PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::live_responder::LiveResponder;

/// `LiveResponder::class`.
pub(super) const LIVE_RESPONDER: &str = "Symfony\\UX\\LiveComponent\\LiveResponder";

const METHODS: [&str; 7] = [
    "emit",
    "emitUp",
    "emitSelf",
    "dispatchBrowserEvent",
    "getEventsToEmit",
    "getBrowserEventsToDispatch",
    "reset",
];

/// `responder` as the PHP object of the service.
#[must_use]
pub fn live_responder_value(responder: Handle<LiveResponder>) -> Value {
    Value::Object(Arc::new(LiveResponderObject(responder)))
}

/// The responder of the PHP object `value`, `None` for another value.
pub(super) fn responder_of(value: &Value) -> Option<Handle<LiveResponder>> {
    value
        .as_object()
        .and_then(|object| object.downcast_ref::<LiveResponderObject>())
        .map(|responder| responder.0.clone())
}

#[derive(Debug)]
struct LiveResponderObject(Handle<LiveResponder>);

/// The arguments of a call of `method`.
struct Arguments<'a> {
    method: &'a str,
    values: &'a [Value],
}

impl Arguments<'_> {
    /// The `TypeError` for the argument at `index`.
    fn refused(&self, index: usize, name: &str, r#type: &str, given: &Value) -> Thrown {
        Thrown::new(
            "TypeError",
            format!(
                "{LIVE_RESPONDER}::{}(): Argument #{} (${name}) must be of type {type}, {} given",
                self.method,
                index + 1,
                given.debug_type()
            ),
            0,
        )
    }

    /// The `string $name` at the first position.
    fn event(&self, name: &str) -> Result<String, Thrown> {
        let Some(value) = self.values.first() else {
            return Err(Thrown::new(
                "ArgumentCountError",
                format!(
                    "Too few arguments to function {LIVE_RESPONDER}::{}(), 0 passed and at least 1 expected",
                    self.method
                ),
                0,
            ));
        };
        text(value).ok_or_else(|| self.refused(0, name, "string", value))
    }

    /// The `array $name = []` at the second position.
    fn data(&self, name: &str) -> Result<PhpArray, Thrown> {
        match self.values.get(1) {
            None => Ok(PhpArray::new()),
            Some(Value::Array(data)) => Ok(data.clone()),
            Some(other) => Err(self.refused(1, name, "array", other)),
        }
    }

    /// The `?string $componentName = null` at the third position.
    fn component_name(&self) -> Result<Option<String>, Thrown> {
        match self.values.get(2) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => text(value)
                .map(Some)
                .ok_or_else(|| self.refused(2, "componentName", "?string", value)),
        }
    }
}

/// `value` as a `string` parameter takes it: no null and no array.
fn text(value: &Value) -> Option<String> {
    match value {
        Value::Null | Value::Array(_) => None,
        value => value
            .to_php_string()
            .as_ref()
            .map(PhpString::to_string_lossy)
            .map(std::borrow::Cow::into_owned),
    }
}

impl LiveResponderObject {
    /// `$this->$method(...$values)`.
    fn call(&self, method: &str, values: &[Value]) -> Result<Value, Thrown> {
        let arguments = Arguments { method, values };
        match method {
            "emit" | "emitUp" => {
                let event = arguments.event("eventName")?;
                let data = arguments.data("data")?;
                let component = arguments.component_name()?;
                let component = component.as_deref();
                self.0.with_mut(|responder| match method {
                    "emit" => responder.emit(&event, data, component),
                    _ => responder.emit_up(&event, data, component),
                });
            }
            "emitSelf" => {
                let event = arguments.event("eventName")?;
                let data = arguments.data("data")?;
                self.0
                    .with_mut(|responder| responder.emit_self(&event, data));
            }
            "dispatchBrowserEvent" => {
                let event = arguments.event("event")?;
                let payload = arguments.data("payload")?;
                self.0
                    .with_mut(|responder| responder.dispatch_browser_event(&event, payload));
            }
            "getEventsToEmit" => {
                return Ok(Value::Array(self.0.with(LiveResponder::get_events_to_emit)));
            }
            "getBrowserEventsToDispatch" => {
                return Ok(Value::Array(
                    self.0.with(LiveResponder::get_browser_events_to_dispatch),
                ));
            }
            _ => self.0.with_mut(LiveResponder::reset),
        }
        Ok(Value::Null)
    }
}

impl PhpObject for LiveResponderObject {
    fn class(&self) -> &str {
        LIVE_RESPONDER
    }

    /// The properties are private.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let method = METHODS
            .into_iter()
            .find(|method| method.eq_ignore_ascii_case(name))?;
        Some(self.call(method, arguments))
    }
}
