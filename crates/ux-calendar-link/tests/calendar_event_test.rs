//! Port of tests/CalendarEventTest.php.
//!
//! Upstream: symfony/ux-calendar-link tests/CalendarEventTest.php

use php_date::DateTimeImmutable;
use rstest::rstest;
use symfony_ux_calendar_link::calendar_event::{CalendarEvent, EventOptions};

/// `new \DateTimeImmutable($text)` in the default zone.
fn local(text: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(text, None).unwrap()
}

#[test]
fn testRejectsEmptyTitle() {
    let error = CalendarEvent::new(
        "   ",
        &local("2026-05-14 09:00"),
        &local("2026-05-14 10:00"),
        EventOptions::default(),
    )
    .unwrap_err();
    assert!(error.is_invalid_argument());
}

#[test]
fn testRejectsEndBeforeStart() {
    let error = CalendarEvent::new(
        "Demo",
        &local("2026-05-14 10:00"),
        &local("2026-05-14 09:00"),
        EventOptions::default(),
    )
    .unwrap_err();
    assert!(error.is_invalid_argument());
}

#[rstest]
#[case("https://example.com/event\r\nATTENDEE:mailto:someone@example.com")]
#[case("https://example.com/event\nBEGIN:VALARM")]
#[case("https://example.com/event\r")]
#[case("https://example.com/\0event")]
#[case("https://example.com/\tevent")]
fn testRejectsUrlWithControlCharacters(#[case] url: &str) {
    let error = CalendarEvent::new(
        "Demo",
        &local("2026-05-14 09:00"),
        &local("2026-05-14 10:00"),
        EventOptions {
            url: Some(url.to_owned()),
            ..EventOptions::default()
        },
    )
    .unwrap_err();
    assert!(error.is_invalid_argument());
    assert!(
        error
            .to_string()
            .ends_with("Event URL must not contain control characters."),
        "{error}"
    );
}
