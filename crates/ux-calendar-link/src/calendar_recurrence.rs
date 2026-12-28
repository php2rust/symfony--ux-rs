//! Port of src/CalendarRecurrence.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/CalendarRecurrence.php

use std::borrow::Cow;

use php_date::{DateTimeImmutable, DateTimeZone};

use crate::exception::{Error, Result};

/// `CalendarRecurrence::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\CalendarRecurrence";

/// `final class CalendarRecurrence`.
#[derive(Debug, Clone, PartialEq)]
pub struct CalendarRecurrence {
    /// `$rrule`.
    pub rrule: String,
    until: Option<DateTimeImmutable>,
}

/// The arguments of the factories: `interval` (default 1), `count`,
/// `until`.
#[derive(Debug, Clone)]
pub struct Repeat {
    /// `$interval` (default 1).
    pub interval: i64,
    /// `$count` (default `null`).
    pub count: Option<i64>,
    /// `$until` (default `null`).
    pub until: Option<DateTimeImmutable>,
}

impl Default for Repeat {
    fn default() -> Self {
        Self {
            interval: 1,
            count: None,
            until: None,
        }
    }
}

impl CalendarRecurrence {
    /// `minutely(...)`.
    ///
    /// # Errors
    ///
    /// See [`Self::daily`].
    pub fn minutely(repeat: Repeat) -> Result<Self> {
        Self::from_parts("MINUTELY", repeat)
    }

    /// `daily(...)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an interval or count below 1, or a
    /// count with an until date.
    pub fn daily(repeat: Repeat) -> Result<Self> {
        Self::from_parts("DAILY", repeat)
    }

    /// `weekly(...)`.
    ///
    /// # Errors
    ///
    /// See [`Self::daily`].
    pub fn weekly(repeat: Repeat) -> Result<Self> {
        Self::from_parts("WEEKLY", repeat)
    }

    /// `monthly(...)`.
    ///
    /// # Errors
    ///
    /// See [`Self::daily`].
    pub fn monthly(repeat: Repeat) -> Result<Self> {
        Self::from_parts("MONTHLY", repeat)
    }

    /// `yearly(...)`.
    ///
    /// # Errors
    ///
    /// See [`Self::daily`].
    pub fn yearly(repeat: Repeat) -> Result<Self> {
        Self::from_parts("YEARLY", repeat)
    }

    /// `getRrule($allDay)` (`@internal`): the rule for an event, whose
    /// `UNTIL` must be a date when `DTSTART` is a date
    /// (<https://datatracker.ietf.org/doc/html/rfc5545#section-3.3.10>).
    #[must_use]
    pub fn get_rrule(&self, all_day: bool) -> Cow<'_, str> {
        let Some(until) = self.until.as_ref().filter(|_| all_day) else {
            return Cow::Borrowed(&self.rrule);
        };
        let until = format!("UNTIL={}", until.format("Ymd"));
        // preg_replace('/UNTIL=[^;]+/', ...)
        let parts: Vec<&str> = self
            .rrule
            .split(';')
            .map(|part| {
                if part.starts_with("UNTIL=") {
                    &until
                } else {
                    part
                }
            })
            .collect();
        Cow::Owned(parts.join(";"))
    }

    fn from_parts(frequency: &str, repeat: Repeat) -> Result<Self> {
        let Repeat {
            interval,
            count,
            until,
        } = repeat;
        if interval < 1 {
            return Err(Error::InvalidArgument(format!(
                "Recurrence \"interval\" must be >= 1, got {interval}."
            )));
        }

        if count.is_some() && until.is_some() {
            return Err(Error::InvalidArgument(
                "Recurrence \"count\" and \"until\" are mutually exclusive.".to_owned(),
            ));
        }

        if let Some(count) = count
            && count < 1
        {
            return Err(Error::InvalidArgument(format!(
                "Recurrence \"count\" must be >= 1, got {count}."
            )));
        }

        let mut parts = vec![format!("FREQ={frequency}")];

        if interval != 1 {
            parts.push(format!("INTERVAL={interval}"));
        }

        if let Some(count) = count {
            parts.push(format!("COUNT={count}"));
        }

        if let Some(until) = &until {
            parts.push(format!(
                "UNTIL={}",
                until
                    .set_timezone(&DateTimeZone::utc())
                    .format("Ymd\\THis\\Z")
            ));
        }

        Ok(Self {
            rrule: parts.join(";"),
            until,
        })
    }
}
