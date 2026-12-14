//! Port of src/CalendarReminder.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/CalendarReminder.php

use crate::exception::{Error, Result};

/// `CalendarReminder::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\CalendarReminder";

/// `final class CalendarReminder`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarReminder {
    /// `$minutesBefore`.
    pub minutes_before: i64,
    /// `$description`.
    pub description: String,
}

/// The named arguments of [`CalendarReminder::before`]; each defaults to
/// 0 (the description to `''`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Before {
    /// `$weeks`.
    pub weeks: i64,
    /// `$days`.
    pub days: i64,
    /// `$hours`.
    pub hours: i64,
    /// `$minutes`.
    pub minutes: i64,
    /// `$description`.
    pub description: String,
}

impl CalendarReminder {
    /// `CalendarReminder::before(weeks: ..., days: ..., hours: ...,
    /// minutes: ..., description: ...)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the total is not above 0.
    pub fn before(args: Before) -> Result<Self> {
        let total = args.weeks * 10080 + args.days * 1440 + args.hours * 60 + args.minutes;
        if total <= 0 {
            return Err(Error::InvalidArgument(
                "Reminder total duration must be > 0.".to_owned(),
            ));
        }

        Ok(Self {
            minutes_before: total,
            description: args.description,
        })
    }
}
