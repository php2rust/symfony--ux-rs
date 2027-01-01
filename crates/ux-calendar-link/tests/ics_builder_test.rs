//! Port of tests/Ics/IcsBuilderTest.php.
//!
//! Upstream: symfony/ux-calendar-link tests/Ics/IcsBuilderTest.php

#![expect(
    clippy::disallowed_types,
    reason = "a clock is shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_date::{DateTimeImmutable, DateTimeZone};
use rstest::{fixture, rstest};
use symfony_clock::{MockClock, SharedClock};
use symfony_uid::Uuid;
use symfony_uid::factory::{MockUuidFactory, MockValue};
use symfony_ux_calendar_link::calendar_event::{CalendarEvent, EventOptions};
use symfony_ux_calendar_link::calendar_recurrence::{CalendarRecurrence, Repeat};
use symfony_ux_calendar_link::calendar_reminder::{Before, CalendarReminder};
use symfony_ux_calendar_link::ics::ics_builder::{AnyUuidFactory, IcsBuilder};

use crate::{date, event};

/// `setUp()`: the builder with a clock at 2026-05-14 08:30:00 UTC.
#[fixture]
fn builder() -> IcsBuilder {
    let clock: SharedClock =
        Arc::new(MockClock::new(date("2026-05-14 08:30:00", "UTC"), None).unwrap());
    IcsBuilder::new(None, Some(clock)).unwrap()
}

/// The 09:00 to 10:00 UTC event `Demo` with `options`.
fn demo(options: EventOptions) -> CalendarEvent {
    event(
        "Demo",
        &date("2026-05-14 09:00", "UTC"),
        &date("2026-05-14 10:00", "UTC"),
        options,
    )
}

/// `preg_match('/^UID:(.+)$/m', $ics, $m)`'s `$m[1]`.
fn uid(ics: &str) -> String {
    ics.split('\n')
        .find_map(|line| line.strip_prefix("UID:"))
        .expect("a UID line")
        .to_owned()
}

#[rstest]
fn testDtstampUsesTheInjectedClock(builder: IcsBuilder) {
    let event = demo(EventOptions::default());

    assert!(
        builder
            .build(&event)
            .unwrap()
            .contains("DTSTAMP:20260514T083000Z\r\n")
    );
}

#[rstest]
fn testUidIsStableForTheSameEvent(builder: IcsBuilder) {
    let event = demo(EventOptions::default());

    let first = uid(&builder.build(&event).unwrap());
    let second = uid(&builder.build(&event).unwrap());

    assert_eq!(first, second);
}

#[rstest]
fn testDifferentEventsGetDifferentUids(builder: IcsBuilder) {
    let start = date("2026-05-14 09:00", "UTC");
    let end = date("2026-05-14 10:00", "UTC");

    let first = uid(&builder
        .build(&event("Demo", &start, &end, EventOptions::default()))
        .unwrap());
    let second = uid(&builder
        .build(&event("Other", &start, &end, EventOptions::default()))
        .unwrap());

    assert_ne!(first, second);
}

#[test]
fn testUidIsDerivedThroughTheInjectedUuidFactory() {
    // MockUuidFactory::nameBased() throws unless the UID matches the v5 it recomputes,
    // which pins both the namespace and the identity string the UID is derived from.
    let builder = IcsBuilder::new(
        Some(AnyUuidFactory::Mock(MockUuidFactory::new(
            [MockValue::from("66da134f-b0c7-54b1-924b-afa4fbe3f952")],
            None,
            None,
        ))),
        None,
    )
    .unwrap();

    let event = demo(EventOptions {
        location: Some("Paris".to_owned()),
        ..EventOptions::default()
    });

    assert!(
        builder
            .build(&event)
            .unwrap()
            .contains("UID:66da134f-b0c7-54b1-924b-afa4fbe3f952\r\n")
    );
}

#[rstest]
fn testExplicitUidTakesPrecedence(builder: IcsBuilder) {
    let event = demo(EventOptions {
        uid: Some(Uuid::from_string(b"5fc53010-1267-4f8e-bc28-1d7ae55a7c99").unwrap()),
        ..EventOptions::default()
    });

    assert!(
        builder
            .build(&event)
            .unwrap()
            .contains("UID:5fc53010-1267-4f8e-bc28-1d7ae55a7c99\r\n")
    );
}

#[rstest]
fn testMinimalTimedEventStructure(builder: IcsBuilder) {
    let event = demo(EventOptions::default());

    let ics = builder.build(&event).unwrap();

    assert!(ics.contains(concat!(
        "DTSTART:20260514T090000Z\r\n",
        "DTEND:20260514T100000Z\r\n",
        "SUMMARY:Demo\r\n",
        "END:VEVENT\r\n",
        "END:VCALENDAR\r\n",
    )));
}

#[rstest]
fn testAllDayEventUsesValueDateAndIncrementsEnd(builder: IcsBuilder) {
    let event = event(
        "Conf",
        &date("2026-05-14", "UTC"),
        &date("2026-05-15", "UTC"),
        EventOptions {
            all_day: true,
            ..EventOptions::default()
        },
    );

    let ics = builder.build(&event).unwrap();

    assert!(ics.contains("DTSTART;VALUE=DATE:20260514\r\n"));
    assert!(ics.contains("DTEND;VALUE=DATE:20260516\r\n"));
}

#[rstest]
#[case::with_DST("Europe/Paris")]
#[case::without_DST("Asia/Kolkata")]
fn testTimedEventInRegionZoneUsesTzid(builder: IcsBuilder, #[case] timezone: &str) {
    let event = event(
        "Standup",
        &date("2026-07-01 09:00", timezone),
        &date("2026-07-01 09:30", timezone),
        EventOptions::default(),
    );

    let ics = builder.build(&event).unwrap();

    assert!(ics.contains(&format!("BEGIN:VTIMEZONE\r\nTZID:{timezone}\r\n")));
    assert!(ics.contains(&format!("DTSTART;TZID={timezone}:20260701T090000\r\n")));
    assert!(ics.contains(&format!("DTEND;TZID={timezone}:20260701T093000\r\n")));
}

#[rstest]
fn testNamedZoneEmitsVtimezoneWithDstRules(builder: IcsBuilder) {
    let event = event(
        "Standup",
        &date("2026-07-01 09:00", "Europe/Paris"),
        &date("2026-07-01 09:30", "Europe/Paris"),
        EventOptions {
            recurrence: Some(CalendarRecurrence::weekly(Repeat::default()).unwrap()),
            ..EventOptions::default()
        },
    );

    let ics = builder.build(&event).unwrap();

    assert!(ics.contains("BEGIN:VTIMEZONE\r\nTZID:Europe/Paris\r\n"));
    assert!(ics.contains("BEGIN:DAYLIGHT\r\n"));
    assert!(ics.contains("TZOFFSETTO:+0200\r\n"));
    assert!(ics.contains("RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\r\n"));
    assert!(ics.contains("BEGIN:STANDARD\r\n"));
    assert!(ics.contains("TZOFFSETTO:+0100\r\n"));
    assert!(ics.contains("RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\n"));
}

#[rstest]
fn testZoneWithoutDstEmitsSingleFixedObservance(builder: IcsBuilder) {
    let event = event(
        "Standup",
        &date("2026-07-01 09:00", "Asia/Kolkata"),
        &date("2026-07-01 09:30", "Asia/Kolkata"),
        EventOptions::default(),
    );

    let ics = builder.build(&event).unwrap();

    assert!(ics.contains("BEGIN:STANDARD\r\n"));
    assert!(ics.contains("TZOFFSETFROM:+0530\r\nTZOFFSETTO:+0530\r\n"));
    assert!(!ics.contains("BEGIN:DAYLIGHT"));
    assert!(!ics.contains("RRULE"));
}

#[rstest]
#[case::ISO_timestamp_ending_in_Z("Z", "20260514T090000Z")]
#[case::UTC(" UTC", "20260514T090000Z")]
#[case::zero_offset("+00:00", "20260514T090000Z")]
#[case::positive_offset("+05:30", "20260514T033000Z")]
#[case::negative_offset("-04:00", "20260514T130000Z")]
#[case::offset_with_seconds("+01:23:45", "20260514T073615Z")]
#[case::GMT_abbreviation(" GMT", "20260514T090000Z")]
#[case::standard_time_abbreviation(" EST", "20260514T140000Z")]
#[case::daylight_time_abbreviation(" EDT", "20260514T130000Z")]
fn testTimedEventInFixedZoneUsesUtc(
    builder: IcsBuilder,
    #[case] timezone: &str,
    #[case] expected_start: &str,
) {
    let event = event(
        "Demo",
        &DateTimeImmutable::new(&format!("2026-05-14T09:00:00{timezone}"), None).unwrap(),
        &DateTimeImmutable::new(&format!("2026-05-14T10:00:00{timezone}"), None).unwrap(),
        EventOptions::default(),
    );
    let expected_end = DateTimeImmutable::create_from_format(
        "Ymd\\THis\\Z",
        expected_start,
        Some(&DateTimeZone::utc()),
    )
    .unwrap()
    .modify("+1 hour")
    .unwrap()
    .format("Ymd\\THis\\Z");

    let ics = builder.build(&event).unwrap();

    assert!(!ics.contains("BEGIN:VTIMEZONE"));
    assert!(!ics.contains("TZID"));
    assert!(ics.contains(&format!("DTSTART:{expected_start}\r\n")));
    assert!(ics.contains(&format!("DTEND:{expected_end}\r\n")));
}

#[rstest]
fn testTextEscaping(builder: IcsBuilder) {
    let event = event(
        "Symfony, UX; test",
        &date("2026-05-14 09:00", "UTC"),
        &date("2026-05-14 10:00", "UTC"),
        EventOptions {
            description: Some("Line 1\nLine 2".to_owned()),
            location: Some("A\\B".to_owned()),
            ..EventOptions::default()
        },
    );

    let ics = builder.build(&event).unwrap();

    assert!(ics.contains("SUMMARY:Symfony\\, UX\\; test\r\n"));
    assert!(ics.contains("DESCRIPTION:Line 1\\nLine 2"));
    assert!(ics.contains("LOCATION:A\\\\B"));
}

#[rstest]
fn testLineFoldingAtSeventyFiveOctets(builder: IcsBuilder) {
    let event = demo(EventOptions {
        description: Some("a".repeat(300)),
        ..EventOptions::default()
    });

    let ics = builder.build(&event).unwrap();

    let long: Vec<&str> = ics.split("\r\n").filter(|line| line.len() > 75).collect();
    assert!(long.is_empty(), "Lines exceed 75 octets: {long:?}");
}

/// `CalendarReminder::before(...)`.
fn reminder(before: Before) -> CalendarReminder {
    CalendarReminder::before(before).unwrap()
}

#[rstest]
#[case::minutes(reminder(Before { minutes: 15, ..Before::default() }), "-PT15M")]
#[case::exact_hours(reminder(Before { hours: 2, ..Before::default() }), "-PT2H")]
#[case::exact_days(reminder(Before { days: 1, ..Before::default() }), "-P1D")]
#[case::exact_weeks(reminder(Before { weeks: 1, ..Before::default() }), "-P1W")]
#[case::mixed_not_divisible_by_60(
    reminder(Before { hours: 23, minutes: 88, ..Before::default() }),
    "-PT1468M"
)]
#[case::mixed_hours_and_minutes(
    reminder(Before { hours: 1, minutes: 30, ..Before::default() }),
    "-PT90M"
)]
fn testTriggerFormat(
    builder: IcsBuilder,
    #[case] reminder: CalendarReminder,
    #[case] expected_trigger: &str,
) {
    let event = demo(EventOptions {
        reminders: vec![reminder],
        ..EventOptions::default()
    });

    assert!(
        builder
            .build(&event)
            .unwrap()
            .contains(&format!("TRIGGER:{expected_trigger}\r\n"))
    );
}

#[rstest]
fn testValarmBlockFromReminders(builder: IcsBuilder) {
    let event = demo(EventOptions {
        reminders: vec![reminder(Before {
            minutes: 15,
            description: "Stand-up".to_owned(),
            ..Before::default()
        })],
        ..EventOptions::default()
    });

    let ics = builder.build(&event).unwrap();

    assert!(ics.contains("BEGIN:VALARM\r\n"));
    assert!(ics.contains("TRIGGER:-PT15M\r\n"));
    assert!(ics.contains("END:VALARM\r\n"));
}

#[rstest]
fn testRrulePassthrough(builder: IcsBuilder) {
    let event = event(
        "Weekly",
        &date("2026-05-14 09:00", "UTC"),
        &date("2026-05-14 10:00", "UTC"),
        EventOptions {
            recurrence: Some(
                CalendarRecurrence::weekly(Repeat {
                    count: Some(10),
                    ..Repeat::default()
                })
                .unwrap(),
            ),
            ..EventOptions::default()
        },
    );

    let ics = builder.build(&event).unwrap();

    assert!(ics.contains("RRULE:FREQ=WEEKLY;COUNT=10\r\n"));
}

/// The `BEGIN:(STANDARD|DAYLIGHT)` and `DTSTART` pairs, sorted.
fn onsets(ics: &str) -> Vec<String> {
    let lines: Vec<&str> = ics.split("\r\n").collect();
    let mut onsets: Vec<String> = lines
        .windows(2)
        .filter_map(|pair| {
            let kind = pair[0].strip_prefix("BEGIN:")?;
            let start = pair[1].strip_prefix("DTSTART:")?;
            Some(format!("{kind} {start}"))
        })
        .collect();
    onsets.sort();
    onsets
}

/// The event of 30 minutes at `start` in `zone`.
fn standup(start: &str, zone: &str, options: EventOptions) -> CalendarEvent {
    standup_at(&date(start, zone), options)
}

/// [`standup`] at `start`.
fn standup_at(start: &DateTimeImmutable, options: EventOptions) -> CalendarEvent {
    let end = start.modify("+30 minutes").unwrap();
    event("Standup", start, &end, options)
}

#[rstest]
#[case::summer_time("2026-07-01 09:00", ["DAYLIGHT 20260329T020000", "STANDARD 20251026T030000"])]
#[case::winter_time("2026-12-01 09:00", ["DAYLIGHT 20260329T020000", "STANDARD 20261025T030000"])]
#[case::day_of_the_transition("2026-03-29 09:00", ["DAYLIGHT 20260329T020000", "STANDARD 20251026T030000"])]
fn testVtimezoneRulesStartBeforeTheEvent(
    builder: IcsBuilder,
    #[case] start: &str,
    #[case] expected_onsets: [&str; 2],
) {
    let event = standup(start, "Europe/Paris", EventOptions::default());

    assert_eq!(expected_onsets, *onsets(&builder.build(&event).unwrap()));
}

#[rstest]
fn testZoneThatStoppedUsingDstEmitsNonRecurringRules(builder: IcsBuilder) {
    // Iran has not changed the clocks since September 2022
    let event = standup("2023-06-01 09:00", "Asia/Tehran", EventOptions::default());

    let ics = builder.build(&event).unwrap();

    assert!(
        ics.contains("BEGIN:STANDARD\r\nDTSTART:20220922T000000\r\nTZOFFSETFROM:+0430\r\nTZOFFSETTO:+0330\r\n"),
        "{ics}"
    );
    assert!(!ics.contains("RRULE"), "{ics}");
}

#[rstest]
fn testZoneBeforeItsFirstTransitionStartsWithTheCurrentOffset(builder: IcsBuilder) {
    // Kazakhstan moved to a single time zone on March 1, 2024
    let event = standup("2023-06-01 09:00", "Asia/Almaty", EventOptions::default());

    let ics = builder.build(&event).unwrap();

    assert!(
        ics.contains("BEGIN:STANDARD\r\nDTSTART:20210601T090000\r\nTZOFFSETFROM:+0600\r\nTZOFFSETTO:+0600\r\n"),
        "{ics}"
    );
    assert!(
        ics.contains("BEGIN:STANDARD\r\nDTSTART:20240301T000000\r\nTZOFFSETFROM:+0600\r\nTZOFFSETTO:+0500\r\n"),
        "{ics}"
    );
}

#[rstest]
#[case(99_999_999)]
#[case(292_277_026_596)]
fn testVtimezoneOfAFarYearUsesTheRulesOfTheLastFourDigitYears(
    builder: IcsBuilder,
    #[case] year: i64,
) {
    let start = date("2026-07-01 09:00", "Europe/Paris")
        .set_date(year, 7, 1)
        .unwrap();
    let ics = builder
        .build(&standup_at(&start, EventOptions::default()))
        .unwrap();

    assert!(
        onsets(&ics)
            .iter()
            .any(|onset| onset.starts_with("DAYLIGHT 999") && onset.len() == 24),
        "{ics}"
    );
    assert!(ics.contains("RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\r\n"));
    assert!(ics.contains("RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\n"));
}

#[rstest]
fn testUntilOfAllDayEventIsDate(builder: IcsBuilder) {
    let event = event(
        "Trip",
        &date("2026-05-14", "Europe/Paris"),
        &date("2026-05-14", "Europe/Paris"),
        EventOptions {
            all_day: true,
            recurrence: Some(
                CalendarRecurrence::daily(Repeat {
                    interval: 2,
                    until: Some(date("2026-05-20", "Europe/Paris")),
                    ..Repeat::default()
                })
                .unwrap(),
            ),
            ..EventOptions::default()
        },
    );

    let ics = builder.build(&event).unwrap();

    assert!(ics.contains("RRULE:FREQ=DAILY;INTERVAL=2;UNTIL=20260520\r\n"));
}

#[rstest]
fn testUntilOfTimedEventIsUtc(builder: IcsBuilder) {
    let options = EventOptions {
        recurrence: Some(
            CalendarRecurrence::daily(Repeat {
                until: Some(date("2026-05-20 18:00", "Europe/Paris")),
                ..Repeat::default()
            })
            .unwrap(),
        ),
        ..EventOptions::default()
    };

    let ics = builder
        .build(&standup("2026-05-14 09:00", "Europe/Paris", options))
        .unwrap();

    assert!(ics.contains("RRULE:FREQ=DAILY;UNTIL=20260520T160000Z\r\n"));
}

/// In these zones the winter time is the daylight saving time, or was. The
/// lines are those of PHP.
///
/// Upstream: none
#[rstest]
#[case::ireland("Europe/Dublin", &[
    "BEGIN:DAYLIGHT", "DTSTART:20251026T020000", "TZOFFSETFROM:+0100", "TZOFFSETTO:+0000",
    "TZNAME:GMT", "RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU", "END:DAYLIGHT",
    "BEGIN:STANDARD", "DTSTART:20260329T010000", "TZOFFSETFROM:+0000", "TZOFFSETTO:+0100",
    "TZNAME:IST", "RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU", "END:STANDARD",
])]
#[case::morocco("Africa/Casablanca", &[
    "BEGIN:DAYLIGHT", "DTSTART:20260215T030000", "TZOFFSETFROM:+0100", "TZOFFSETTO:+0000",
    "TZNAME:+00", "END:DAYLIGHT",
    "BEGIN:STANDARD", "DTSTART:20260322T020000", "TZOFFSETFROM:+0000", "TZOFFSETTO:+0100",
    "TZNAME:+01", "END:STANDARD",
])]
#[case::namibia("Africa/Windhoek", &[
    "BEGIN:STANDARD", "DTSTART:20240701T090000", "TZOFFSETFROM:+0200", "TZOFFSETTO:+0200",
    "TZNAME:CAT", "END:STANDARD",
])]
fn a_zone_with_a_negative_dst_save_has_its_rules(
    builder: IcsBuilder,
    #[case] zone: &str,
    #[case] rules: &[&str],
) {
    let event = standup("2026-07-01 09:00", zone, EventOptions::default());

    let ics = builder.build(&event).unwrap();

    let rules = rules.join("\r\n");
    let expected = format!("BEGIN:VTIMEZONE\r\nTZID:{zone}\r\n{rules}\r\nEND:VTIMEZONE\r\n");
    assert!(ics.contains(&expected), "{ics}");
}
