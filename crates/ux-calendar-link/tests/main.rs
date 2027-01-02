//! The tests, built as one binary: each `tests/*.rs` file is a module;
//! the shared helpers are here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod bundle_integration_test;
mod calendar_event_test;
mod calendar_recurrence_test;
mod calendar_reminder_test;
mod google_calendar_link_provider_test;
mod ics_builder_test;
mod ics_calendar_link_provider_test;
mod kernel_recorded;
mod named_functions_test;
mod office365_calendar_link_provider_test;
mod outlook_calendar_link_provider_test;
mod test_kernel;

mod generated {
    include!(concat!(env!("OUT_DIR"), "/templates.rs"));
}

use php_date::{DateTimeImmutable, DateTimeZone};
use php_value::vars::parse_str;
use php_value::{Key, PhpArray, Value};
use symfony_ux_calendar_link::calendar_event::{CalendarEvent, EventOptions};

/// `new \DateTimeImmutable($text, new \DateTimeZone($zone))`.
pub(crate) fn date(text: &str, zone: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(text, Some(&DateTimeZone::new(zone).unwrap())).unwrap()
}

/// `new CalendarEvent($title, $start, $end, ...)`.
pub(crate) fn event(
    title: &str,
    start: &DateTimeImmutable,
    end: &DateTimeImmutable,
    options: EventOptions,
) -> CalendarEvent {
    CalendarEvent::new(title, start, end, options).unwrap()
}

/// `parse_str(parse_url($url, PHP_URL_QUERY), $params)`.
pub(crate) fn query_params(url: &str) -> PhpArray {
    let query = url.split_once('?').map_or("", |(_, q)| q);
    parse_str(query.as_bytes())
}

/// `$params[$key]`, as a string.
pub(crate) fn param(params: &PhpArray, key: &str) -> String {
    match params.get(&Key::from(key)) {
        Some(Value::String(s)) => s.to_string_lossy().into_owned(),
        other => panic!("{key}: {other:?}"),
    }
}
