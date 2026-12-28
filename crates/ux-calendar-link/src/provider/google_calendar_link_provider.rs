//! Port of src/Provider/GoogleCalendarLinkProvider.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/Provider/GoogleCalendarLinkProvider.php

use php_date::DateTimeZone;
use php_value::url::{QueryEncoding, http_build_query_with};
use php_value::{Key, PhpArray, Value, php_array};

use crate::calendar_event::CalendarEvent;
use crate::calendar_link::CalendarLink;
use crate::exception::Result;
use crate::provider::calendar_link_provider_interface::CalendarLinkProviderInterface;

/// `GoogleCalendarLinkProvider::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\Provider\\GoogleCalendarLinkProvider";

const BASE_URL: &str = "https://calendar.google.com/calendar/render";

/// `final class GoogleCalendarLinkProvider`.
#[derive(Debug, Clone, Copy, Default)]
pub struct GoogleCalendarLinkProvider;

impl CalendarLinkProviderInterface for GoogleCalendarLinkProvider {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn get_name(&self) -> &'static str {
        "google"
    }

    fn get_label(&self) -> &'static str {
        "Google Calendar"
    }

    fn generate(&self, event: &CalendarEvent) -> Result<CalendarLink> {
        let mut params: PhpArray = php_array![
            "action" => "TEMPLATE",
            "text" => event.title.as_str(),
            "dates" => format_dates(event)?,
        ];

        if let Some(description) = event.description.as_deref().filter(|d| !d.is_empty()) {
            params.insert(Key::from("details"), Value::from(description));
        }

        if let Some(location) = event.location.as_deref().filter(|l| !l.is_empty()) {
            params.insert(Key::from("location"), Value::from(location));
        }

        if let Some(recurrence) = &event.recurrence {
            // Google expects the literal "RRULE:" prefix.
            params.insert(
                Key::from("recur"),
                Value::from(format!("RRULE:{}", recurrence.get_rrule(event.all_day))),
            );
        }

        // Google Calendar deeplinks do not support reminders; $event->reminders is intentionally ignored.

        let query =
            http_build_query_with(&params, b"&", QueryEncoding::Rfc3986).unwrap_or_default();
        let url = format!("{BASE_URL}?{}", String::from_utf8_lossy(&query));

        Ok(CalendarLink::new(self.get_name(), self.get_label(), url))
    }
}

fn format_dates(event: &CalendarEvent) -> Result<String> {
    if event.all_day {
        // Google all-day format: YYYYMMDD/YYYYMMDD (end exclusive).
        let start = event.start.format("Ymd");
        let end = event.end.modify("+1 day")?.format("Ymd");

        return Ok(format!("{start}/{end}"));
    }

    let utc = DateTimeZone::utc();
    let start = event.start.set_timezone(&utc).format("Ymd\\THis\\Z");
    let end = event.end.set_timezone(&utc).format("Ymd\\THis\\Z");

    Ok(format!("{start}/{end}"))
}
