//! Port of tests/Provider/IcsCalendarLinkProviderTest.php.
//!
//! Upstream: symfony/ux-calendar-link tests/Provider/IcsCalendarLinkProviderTest.php

use php_value::base64::decode_strict;
use symfony_ux_calendar_link::calendar_event::EventOptions;
use symfony_ux_calendar_link::ics::ics_builder::IcsBuilder;
use symfony_ux_calendar_link::provider::calendar_link_provider_interface::CalendarLinkProviderInterface as _;
use symfony_ux_calendar_link::provider::ics_calendar_link_provider::IcsCalendarLinkProvider;

use crate::{date, event};

const PREFIX: &str = "data:text/calendar;charset=utf-8;base64,";

#[test]
fn testReturnsDataUri() {
    let provider = IcsCalendarLinkProvider::new(IcsBuilder::new(None, None).unwrap());
    let event = event(
        "Demo",
        &date("2026-05-14 09:00", "UTC"),
        &date("2026-05-14 10:00", "UTC"),
        EventOptions::default(),
    );

    let link = provider.generate(&event).unwrap();

    assert_eq!("ics", link.provider);
    assert!(link.url.starts_with(PREFIX));

    let payload = decode_strict(&link.url.as_bytes()[PREFIX.len()..]).expect("base64");
    let payload = String::from_utf8(payload).expect("a string");
    assert!(payload.contains("BEGIN:VCALENDAR"));
    assert!(payload.contains("SUMMARY:Demo"));
}
