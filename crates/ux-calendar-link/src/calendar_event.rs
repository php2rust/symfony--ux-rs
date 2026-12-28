//! Port of src/CalendarEvent.php: a PHP object, so that templates can be
//! given one (`{{ ux_calendar_link(event, 'google') }}`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/CalendarEvent.php

use php_date::DateTimeImmutable;
use php_value::{PhpArray, PhpObject, Value, php_array};
use symfony_uid::Uuid;

use crate::calendar_recurrence::CalendarRecurrence;
use crate::calendar_reminder::CalendarReminder;
use crate::exception::{Error, Result};

/// `CalendarEvent::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\CalendarEvent";

/// `final class CalendarEvent`.
#[derive(Debug, Clone)]
pub struct CalendarEvent {
    /// `$title`, trimmed.
    pub title: String,
    /// `$start`.
    pub start: DateTimeImmutable,
    /// `$end`.
    pub end: DateTimeImmutable,
    /// `$description`.
    pub description: Option<String>,
    /// `$location`.
    pub location: Option<String>,
    /// `$allDay`.
    pub all_day: bool,
    /// `$url`.
    pub url: Option<String>,
    /// `$recurrence`.
    pub recurrence: Option<CalendarRecurrence>,
    /// `$reminders`.
    pub reminders: Vec<CalendarReminder>,
    /// A stable UID reused across builds so clients update the event
    /// instead of duplicating it; derived from the event content when
    /// `None`.
    pub uid: Option<Uuid>,
}

/// The constructor's optional (named) arguments.
#[derive(Debug, Clone, Default)]
pub struct EventOptions {
    /// `$description` (default `null`).
    pub description: Option<String>,
    /// `$location` (default `null`).
    pub location: Option<String>,
    /// `$allDay` (default `false`).
    pub all_day: bool,
    /// `$url` (default `null`).
    pub url: Option<String>,
    /// `$recurrence` (default `null`).
    pub recurrence: Option<CalendarRecurrence>,
    /// `$reminders` (default `[]`).
    pub reminders: Vec<CalendarReminder>,
    /// `$uid` (default `null`).
    pub uid: Option<Uuid>,
}

/// `trim($text)`: PHP's default characters.
fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

impl CalendarEvent {
    /// `new CalendarEvent($title, $start, $end, ...)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty title or an end before
    /// the start.
    pub fn new(
        title: &str,
        start: &DateTimeImmutable,
        end: &DateTimeImmutable,
        options: EventOptions,
    ) -> Result<Self> {
        if trim(title).is_empty() {
            return Err(Error::InvalidArgument(
                "Event title must not be empty.".to_owned(),
            ));
        }

        if options
            .url
            .as_deref()
            .is_some_and(|url| url.bytes().any(|b| b.is_ascii_control()))
        {
            return Err(Error::InvalidArgument(
                "Event URL must not contain control characters.".to_owned(),
            ));
        }

        let start = DateTimeImmutable::create_from_interface(start);
        let end = DateTimeImmutable::create_from_interface(end);

        if end < start {
            return Err(Error::InvalidArgument(format!(
                "Event end \"{}\" must be on or after start \"{}\".",
                end.format("c"),
                start.format("c")
            )));
        }

        let EventOptions {
            description,
            location,
            all_day,
            url,
            recurrence,
            reminders,
            uid,
        } = options;
        Ok(Self {
            title: title.to_owned(),
            start,
            end,
            description,
            location,
            all_day,
            url,
            recurrence,
            reminders,
            uid,
        })
    }
}

/// An optional string property.
fn nullable(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

impl PhpObject for CalendarEvent {
    fn class(&self) -> &str {
        CLASS
    }

    /// The public properties; the recurrence, reminders and UID are
    /// not readable from PHP values here.
    fn properties(&self) -> PhpArray {
        php_array![
            "start" => Value::new_object(self.start.clone()),
            "end" => Value::new_object(self.end.clone()),
            "title" => self.title.as_str(),
            "description" => nullable(self.description.as_deref()),
            "location" => nullable(self.location.as_deref()),
            "allDay" => self.all_day,
            "url" => nullable(self.url.as_deref()),
        ]
    }
}

impl From<CalendarEvent> for Value {
    fn from(event: CalendarEvent) -> Self {
        Self::new_object(event)
    }
}
