//! Port of src/Provider/AbstractOutlookCalendarLinkProvider.php: the
//! `generate()` that the Outlook.com and Office 365 providers share.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/Provider/AbstractOutlookCalendarLinkProvider.php

use std::borrow::Cow;

use php_date::{DateTimeImmutable, DateTimeZone};
use php_value::url::{QueryEncoding, http_build_query_with};
use php_value::{Key, PhpArray, Value, php_array};

use crate::calendar_event::CalendarEvent;
use crate::calendar_link::CalendarLink;
use crate::exception::Result;

/// `abstract class AbstractOutlookCalendarLinkProvider`: `generate()`,
/// with the subclass's name, label and `getBaseUrl()`.
///
/// # Errors
///
/// The exceptions of the date classes, for a date out of their range.
pub fn generate(
    name: &str,
    label: &str,
    base_url: &str,
    event: &CalendarEvent,
) -> Result<CalendarLink> {
    // The end of all-day events is exclusive.
    let end = if event.all_day {
        Cow::Owned(event.end.modify("+1 day")?)
    } else {
        Cow::Borrowed(&event.end)
    };
    let mut params: PhpArray = php_array![
        "path" => "/calendar/action/compose",
        "rru" => "addevent",
        "subject" => event.title.as_str(),
        "startdt" => format_date(&event.start, event.all_day),
        "enddt" => format_date(&end, event.all_day),
    ];

    if event.all_day {
        params.insert(Key::from("allday"), Value::from("true"));
    }

    if let Some(description) = event.description.as_deref().filter(|d| !d.is_empty()) {
        params.insert(Key::from("body"), Value::from(description));
    }

    if let Some(location) = event.location.as_deref().filter(|l| !l.is_empty()) {
        params.insert(Key::from("location"), Value::from(location));
    }

    // Outlook deeplinks do not support recurrence or reminders; $event->recurrence and $event->reminders are intentionally ignored.

    let query = http_build_query_with(&params, b"&", QueryEncoding::Rfc3986).unwrap_or_default();
    let url = format!("{base_url}?{}", String::from_utf8_lossy(&query));

    Ok(CalendarLink::new(name, label, url))
}

fn format_date(dt: &DateTimeImmutable, all_day: bool) -> String {
    if all_day {
        return dt.format("Y-m-d");
    }

    dt.set_timezone(&DateTimeZone::utc())
        .format("Y-m-d\\TH:i:s\\Z")
}
