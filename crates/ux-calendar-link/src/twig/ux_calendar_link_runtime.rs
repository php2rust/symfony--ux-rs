//! Port of src/Twig/UXCalendarLinkRuntime.php, and the functions that
//! compiled templates call for `ux_calendar_link()` and
//! `ux_calendar_links()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/Twig/UXCalendarLinkRuntime.php

use php_value::{Key, PhpArray, Value};
use twig::Error;
use twig::runtime::{Call, R};

use crate::calendar_event::{self, CalendarEvent};
use crate::calendar_link::CalendarLink;
use crate::dependency_injection::service_objects::RegistryObject;
use crate::exception::{Error as CalendarLinkError, Result};

/// `UXCalendarLinkRuntime::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\Twig\\UXCalendarLinkRuntime";

/// `final class UXCalendarLinkRuntime implements RuntimeExtensionInterface`.
#[derive(Debug, Clone)]
pub struct UxCalendarLinkRuntime {
    registry: RegistryObject,
}

impl UxCalendarLinkRuntime {
    /// `new UXCalendarLinkRuntime($registry)`.
    #[must_use]
    pub const fn new(registry: RegistryObject) -> Self {
        Self { registry }
    }

    /// `link($event, $provider)`.
    ///
    /// # Errors
    ///
    /// `UnknownProviderException`, or the provider's exceptions.
    pub fn link(&self, event: &CalendarEvent, provider: &str) -> Result<CalendarLink> {
        self.registry.registry()?.generate(event, provider)
    }

    /// `links($event)`.
    ///
    /// # Errors
    ///
    /// The providers' exceptions.
    pub fn links(&self, event: &CalendarEvent) -> Result<Vec<(String, CalendarLink)>> {
        self.registry.registry()?.generate_all(event)
    }
}

/// `get_debug_type($value)`, as PHP's `TypeError` names it.
fn debug_type(value: &Value) -> String {
    value.debug_type()
}

/// The `$event` argument.
fn event_argument<'a>(method: &str, value: &'a Value) -> R<&'a CalendarEvent> {
    value
        .as_object()
        .and_then(|object| object.downcast_ref::<CalendarEvent>())
        .ok_or_else(|| {
            Error::exception(
                "TypeError",
                format!(
                    "{CLASS}::{method}(): Argument #1 ($event) must be of type {}, {} given",
                    calendar_event::CLASS,
                    debug_type(value)
                ),
            )
        })
}

/// The `$provider` argument (`string`, scalars coerced as PHP does).
fn provider_argument(value: &Value) -> R<String> {
    match value {
        Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) => Ok(value
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned())),
        Value::Object(object) if object.is_stringable() => Ok(object
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned())),
        other => Err(Error::exception(
            "TypeError",
            format!(
                "{CLASS}::link(): Argument #2 ($provider) must be of type string, {} given",
                debug_type(other)
            ),
        )),
    }
}

/// An exception of the package, thrown into the template.
fn thrown(e: &CalendarLinkError) -> Error {
    Error::exception(e.class(), e.message())
}

/// The `ux_calendar_link` function: `getRuntime(UXCalendarLinkRuntime::class)->link()`.
pub fn link_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let mut arguments = arguments.into_iter();
    let event = arguments.next().unwrap_or_default();
    let event = event_argument("link", &event)?;
    let provider = provider_argument(&arguments.next().unwrap_or_default())?;
    let runtime = call.env.runtime_of::<UxCalendarLinkRuntime>(CLASS)?;
    runtime
        .link(event, &provider)
        .map(Value::from)
        .map_err(|e| thrown(&e))
}

/// The `ux_calendar_links` function: `getRuntime(UXCalendarLinkRuntime::class)->links()`.
pub fn links_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let event = arguments.into_iter().next().unwrap_or_default();
    let event = event_argument("links", &event)?;
    let runtime = call.env.runtime_of::<UxCalendarLinkRuntime>(CLASS)?;
    let links = runtime.links(event).map_err(|e| thrown(&e))?;
    let mut array = PhpArray::new();
    for (name, link) in links {
        array.insert(Key::from(name.as_str()), Value::from(link));
    }
    Ok(Value::Array(array))
}
