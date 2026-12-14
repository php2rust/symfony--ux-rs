//! Port of tests/Provider/Office365CalendarLinkProviderTest.php.
//!
//! Upstream: symfony/ux-calendar-link tests/Provider/Office365CalendarLinkProviderTest.php

use symfony_ux_calendar_link::calendar_event::EventOptions;
use symfony_ux_calendar_link::provider::calendar_link_provider_interface::CalendarLinkProviderInterface as _;
use symfony_ux_calendar_link::provider::office365_calendar_link_provider::Office365CalendarLinkProvider;

use crate::{date, event, param, query_params};

#[test]
fn testOffice365TimedEvent() {
    let provider = Office365CalendarLinkProvider;
    let event = event(
        "Standup",
        &date("2026-05-14 09:00", "UTC"),
        &date("2026-05-14 09:15", "UTC"),
        EventOptions {
            location: Some("Paris".to_owned()),
            ..EventOptions::default()
        },
    );

    let link = provider.generate(&event).unwrap();

    assert_eq!("office365", link.provider);
    assert!(
        link.url
            .starts_with("https://outlook.office.com/calendar/0/deeplink/compose?")
    );

    let params = query_params(&link.url);

    assert_eq!("Standup", param(&params, "subject"));
    assert_eq!("2026-05-14T09:00:00Z", param(&params, "startdt"));
    assert_eq!("2026-05-14T09:15:00Z", param(&params, "enddt"));
    assert_eq!("Paris", param(&params, "location"));
}

#[test]
fn testAllDayEvent() {
    let provider = Office365CalendarLinkProvider;
    let event = event(
        "Bastille Day",
        &date("2026-07-14", "UTC"),
        &date("2026-07-14", "UTC"),
        EventOptions {
            all_day: true,
            ..EventOptions::default()
        },
    );

    let link = provider.generate(&event).unwrap();

    let params = query_params(&link.url);

    assert_eq!("true", param(&params, "allday"));
    assert_eq!("2026-07-14", param(&params, "startdt"));
    assert_eq!("2026-07-14", param(&params, "enddt"));
}
