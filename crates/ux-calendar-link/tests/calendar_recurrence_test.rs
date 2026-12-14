//! Port of tests/CalendarRecurrenceTest.php.
//!
//! Upstream: symfony/ux-calendar-link tests/CalendarRecurrenceTest.php

use php_date::DateTimeImmutable;
use rstest::rstest;
use symfony_ux_calendar_link::calendar_recurrence::{CalendarRecurrence, Repeat};
use symfony_ux_calendar_link::exception::Result;

use crate::date;

#[rstest]
#[case::minutely_default(CalendarRecurrence::minutely(Repeat::default()), "FREQ=MINUTELY")]
#[case::daily_default(CalendarRecurrence::daily(Repeat::default()), "FREQ=DAILY")]
#[case::weekly_default(CalendarRecurrence::weekly(Repeat::default()), "FREQ=WEEKLY")]
#[case::monthly_default(CalendarRecurrence::monthly(Repeat::default()), "FREQ=MONTHLY")]
#[case::yearly_default(CalendarRecurrence::yearly(Repeat::default()), "FREQ=YEARLY")]
#[case::weekly_count(
    CalendarRecurrence::weekly(Repeat { count: Some(10), ..Repeat::default() }),
    "FREQ=WEEKLY;COUNT=10"
)]
#[case::daily_interval(
    CalendarRecurrence::daily(Repeat { interval: 2, ..Repeat::default() }),
    "FREQ=DAILY;INTERVAL=2"
)]
#[case::monthly_interval_and_count(
    CalendarRecurrence::monthly(Repeat { interval: 3, count: Some(4), ..Repeat::default() }),
    "FREQ=MONTHLY;INTERVAL=3;COUNT=4"
)]
fn testFactoriesProduceExpectedRrule(
    #[case] recurrence: Result<CalendarRecurrence>,
    #[case] expected: &str,
) {
    assert_eq!(expected, recurrence.unwrap().rrule);
}

#[test]
fn testUntilIsFormattedAsUtc() {
    let until = date("2026-12-31 09:00:00", "Europe/Paris");
    let recurrence = CalendarRecurrence::weekly(Repeat {
        until: Some(until),
        ..Repeat::default()
    })
    .unwrap();
    assert_eq!("FREQ=WEEKLY;UNTIL=20261231T080000Z", recurrence.rrule);
}

#[rstest]
#[case::count_and_until_together(|| CalendarRecurrence::weekly(Repeat {
    count: Some(5),
    until: Some(DateTimeImmutable::new("2026-12-31", None).unwrap()),
    ..Repeat::default()
}))]
#[case::non_positive_interval(|| CalendarRecurrence::daily(Repeat { interval: 0, ..Repeat::default() }))]
#[case::non_positive_count(|| CalendarRecurrence::daily(Repeat { count: Some(0), ..Repeat::default() }))]
fn testRejectsInvalidArguments(#[case] build: fn() -> Result<CalendarRecurrence>) {
    assert!(build().unwrap_err().is_invalid_argument());
}
