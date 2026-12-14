//! Port of tests/CalendarReminderTest.php.
//!
//! Upstream: symfony/ux-calendar-link tests/CalendarReminderTest.php

use rstest::rstest;
use symfony_ux_calendar_link::calendar_reminder::{Before, CalendarReminder};

#[rstest]
#[case::minutes(Before { minutes: 15, ..Before::default() }, 15)]
#[case::hours(Before { hours: 2, ..Before::default() }, 120)]
#[case::days(Before { days: 1, ..Before::default() }, 1440)]
#[case::weeks(Before { weeks: 1, ..Before::default() }, 10080)]
#[case::hours_and_minutes_additive(Before { hours: 1, minutes: 30, ..Before::default() }, 90)]
fn testBeforeProducesExpectedMinutes(#[case] before: Before, #[case] expected: i64) {
    let reminder = CalendarReminder::before(before).unwrap();
    assert_eq!(expected, reminder.minutes_before);
}

#[test]
fn testDescriptionIsKept() {
    let reminder = CalendarReminder::before(Before {
        hours: 2,
        description: "Leave early".to_owned(),
        ..Before::default()
    })
    .unwrap();
    assert_eq!("Leave early", reminder.description);
}

#[test]
fn testRejectsZeroTotal() {
    let error = CalendarReminder::before(Before::default()).unwrap_err();
    assert!(error.is_invalid_argument());
}

#[test]
fn testRejectsNegativeArgument() {
    let error = CalendarReminder::before(Before {
        minutes: -5,
        ..Before::default()
    })
    .unwrap_err();
    assert!(error.is_invalid_argument());
}
