//! Port of src/CalendarRecurrence.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/CalendarRecurrence.php

use php_date::{DateTimeImmutable, DateTimeZone};

use crate::exception::{Error, Result};

/// `CalendarRecurrence::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\CalendarRecurrence";

/// `final class CalendarRecurrence`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarRecurrence {
    /// `$rrule`.
    pub rrule: String,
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

        if let Some(until) = until {
            parts.push(format!(
                "UNTIL={}",
                DateTimeImmutable::create_from_interface(&until)
                    .set_timezone(&DateTimeZone::utc())
                    .format("Ymd\\THis\\Z")
            ));
        }

        Ok(Self {
            rrule: parts.join(";"),
        })
    }
}
