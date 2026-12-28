//! Port of tests/Provider/GoogleCalendarLinkProviderTest.php.
//!
//! Upstream: symfony/ux-calendar-link tests/Provider/GoogleCalendarLinkProviderTest.php

use symfony_ux_calendar_link::calendar_event::EventOptions;
use symfony_ux_calendar_link::calendar_recurrence::{CalendarRecurrence, Repeat};
use symfony_ux_calendar_link::provider::calendar_link_provider_interface::CalendarLinkProviderInterface as _;
use symfony_ux_calendar_link::provider::google_calendar_link_provider::GoogleCalendarLinkProvider;

use crate::{date, event, param, query_params};

#[test]
fn testTimedEvent() {
    let provider = GoogleCalendarLinkProvider;
    let event = event(
        "Symfony Live",
        &date("2026-05-14 09:00", "UTC"),
        &date("2026-05-14 18:00", "UTC"),
        EventOptions {
            description: Some("Annual conference".to_owned()),
            location: Some("Paris".to_owned()),
            ..EventOptions::default()
        },
    );

    let link = provider.generate(&event).unwrap();

    assert_eq!("google", link.provider);
    assert!(
        link.url
            .starts_with("https://calendar.google.com/calendar/render?")
    );

    let params = query_params(&link.url);

    assert_eq!("Symfony Live", param(&params, "text"));
    assert_eq!("20260514T090000Z/20260514T180000Z", param(&params, "dates"));
    assert_eq!("Paris", param(&params, "location"));
}

#[test]
fn testAllDayEventEndIsExclusive() {
    let provider = GoogleCalendarLinkProvider;
    let event = event(
        "Holiday",
        &date("2026-07-14", "UTC"),
        &date("2026-07-14", "UTC"),
        EventOptions {
            all_day: true,
            ..EventOptions::default()
        },
    );

    let link = provider.generate(&event).unwrap();

    let params = query_params(&link.url);

    assert_eq!("20260714/20260715", param(&params, "dates"));
}

#[test]
fn testUntilOfAllDayEventIsDate() {
    let provider = GoogleCalendarLinkProvider;
    let event = event(
        "Trip",
        &date("2026-05-14", "Europe/Paris"),
        &date("2026-05-14", "Europe/Paris"),
        EventOptions {
            all_day: true,
            recurrence: Some(
                CalendarRecurrence::daily(Repeat {
                    until: Some(date("2026-05-20", "Europe/Paris")),
                    ..Repeat::default()
                })
                .unwrap(),
            ),
            ..EventOptions::default()
        },
    );

    let link = provider.generate(&event).unwrap();

    let params = query_params(&link.url);

    assert_eq!("RRULE:FREQ=DAILY;UNTIL=20260520", param(&params, "recur"));
}
