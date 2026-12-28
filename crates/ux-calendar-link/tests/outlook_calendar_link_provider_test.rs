//! Port of tests/Provider/OutlookCalendarLinkProviderTest.php.
//!
//! Upstream: symfony/ux-calendar-link tests/Provider/OutlookCalendarLinkProviderTest.php

use symfony_ux_calendar_link::calendar_event::EventOptions;
use symfony_ux_calendar_link::provider::calendar_link_provider_interface::CalendarLinkProviderInterface as _;
use symfony_ux_calendar_link::provider::outlook_calendar_link_provider::OutlookCalendarLinkProvider;

use crate::{date, event, param, query_params};

#[test]
fn testOutlookComTimedEvent() {
    let provider = OutlookCalendarLinkProvider;
    let event = event(
        "Symfony Live",
        &date("2026-05-14 09:00", "UTC"),
        &date("2026-05-14 18:00", "UTC"),
        EventOptions {
            location: Some("Paris".to_owned()),
            ..EventOptions::default()
        },
    );

    let link = provider.generate(&event).unwrap();

    assert_eq!("outlook", link.provider);
    assert!(
        link.url
            .starts_with("https://outlook.live.com/calendar/0/deeplink/compose?")
    );

    let params = query_params(&link.url);

    assert_eq!("Symfony Live", param(&params, "subject"));
    assert_eq!("2026-05-14T09:00:00Z", param(&params, "startdt"));
    assert_eq!("2026-05-14T18:00:00Z", param(&params, "enddt"));
}

#[test]
fn testAllDayEventEndIsExclusive() {
    let provider = OutlookCalendarLinkProvider;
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
    assert_eq!("2026-07-15", param(&params, "enddt"));
}
