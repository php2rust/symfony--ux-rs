//! Port of src/Ics/IcsBuilder.php: the iCalendar (RFC 5545) text of an
//! event.
//!
//! The UUID factory is a [`UuidFactory`] or, as in the tests, a
//! [`MockUuidFactory`] (a subclass in PHP). PHP's
//! `$tz->getLocation() !== false` is true exactly for identifier zones
//! (`timezone_type` 3), which is what [`is_region_zone`] reads.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/Ics/IcsBuilder.php

#[expect(
    clippy::disallowed_types,
    reason = "the clock is shared (symfony-clock's SharedClock is an Arc), as PHP shares objects"
)]
use std::sync::Arc;

use php_date::{DateTimeImmutable, DateTimeZone, Transition};
use symfony_clock::{NativeClock, SharedClock};
use symfony_uid::AbstractUid as _;
use symfony_uid::factory::{MockUuidFactory, NameBasedUuidFactory, UuidArg, UuidFactory};

use crate::calendar_event::CalendarEvent;
use crate::calendar_reminder::CalendarReminder;
use crate::exception::Result;

/// `IcsBuilder::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\Ics\\IcsBuilder";

const CRLF: &str = "\r\n";
const PRODID: &str = "-//Symfony//UX Calendar Link//EN";
const TWO_YEARS: i64 = 63_072_000;
/// 0003-01-01T00:00:00Z and 9997-12-31T23:59:59Z, so that two years around
/// them still have four digits.
const MIN_REFERENCE: i64 = -62_072_524_800;
const MAX_REFERENCE: i64 = 253_339_228_799;
/// `Uuid::v5(NAMESPACE_DNS, 'ux.symfony.com')`, frozen: changing it
/// changes every derived UID.
const UID_NAMESPACE: &str = "c7762b19-6d40-547b-9037-e90ffec34fb2";

/// The `?UuidFactory $uuidFactory` argument.
#[derive(Debug, Clone)]
pub enum AnyUuidFactory {
    /// A `UuidFactory`.
    Factory(UuidFactory),
    /// A `MockUuidFactory`.
    Mock(MockUuidFactory),
}

impl AnyUuidFactory {
    /// `nameBased($namespace)`.
    fn name_based(&self, namespace: &str) -> Result<NameBasedUuidFactory> {
        let namespace = Some(UuidArg::from(namespace));
        Ok(match self {
            Self::Factory(factory) => factory.name_based(namespace)?,
            Self::Mock(factory) => factory.name_based(namespace)?,
        })
    }
}

/// `final class IcsBuilder` (`@internal`).
#[derive(Debug, Clone)]
pub struct IcsBuilder {
    uuid_factory: AnyUuidFactory,
    clock: SharedClock,
}

impl IcsBuilder {
    /// `new IcsBuilder($uuidFactory, $clock)`: `new UuidFactory()` and
    /// `new NativeClock()` when not given.
    ///
    /// # Errors
    ///
    /// `new NativeClock()`'s, for an invalid default time zone.
    #[expect(
        clippy::disallowed_types,
        reason = "symfony-clock's SharedClock is an Arc"
    )]
    pub fn new(uuid_factory: Option<AnyUuidFactory>, clock: Option<SharedClock>) -> Result<Self> {
        let clock = match clock {
            Some(clock) => clock,
            None => Arc::new(NativeClock::new(None)?),
        };
        Ok(Self {
            uuid_factory: uuid_factory
                .unwrap_or_else(|| AnyUuidFactory::Factory(UuidFactory::default())),
            clock,
        })
    }

    /// `build($event)`.
    ///
    /// # Errors
    ///
    /// The UUID factory's exceptions.
    pub fn build(&self, event: &CalendarEvent) -> Result<String> {
        let mut lines: Vec<String> = [
            "BEGIN:VCALENDAR",
            "VERSION:2.0",
            &format!("PRODID:{PRODID}"),
            "CALSCALE:GREGORIAN",
            "METHOD:PUBLISH",
        ]
        .map(str::to_owned)
        .to_vec();
        lines.extend(format_vtimezones(event));
        lines.push("BEGIN:VEVENT".to_owned());
        lines.push(format!("UID:{}", self.uid(event)?));
        lines.push(format!("DTSTAMP:{}", format_utc(&self.clock.now())));
        lines.extend(format_date_lines(event)?);
        lines.push(format!("SUMMARY:{}", escape(&event.title)));

        if let Some(description) = event.description.as_deref().filter(|d| !d.is_empty()) {
            lines.push(format!("DESCRIPTION:{}", escape(description)));
        }

        if let Some(location) = event.location.as_deref().filter(|l| !l.is_empty()) {
            lines.push(format!("LOCATION:{}", escape(location)));
        }

        if let Some(url) = event.url.as_deref().filter(|u| !u.is_empty()) {
            lines.push(format!("URL:{url}"));
        }

        if let Some(recurrence) = &event.recurrence {
            lines.push(format!("RRULE:{}", recurrence.get_rrule(event.all_day)));
        }

        for reminder in &event.reminders {
            lines.extend(format_alarm(reminder));
        }

        lines.push("END:VEVENT".to_owned());
        lines.push("END:VCALENDAR".to_owned());

        let folded: Vec<String> = lines.iter().map(|line| fold(line)).collect();

        Ok(folded.join(CRLF) + CRLF)
    }

    fn uid(&self, event: &CalendarEvent) -> Result<String> {
        if let Some(uid) = &event.uid {
            return Ok(uid.to_rfc4122());
        }

        // Derive a stable UUIDv5 from the event identity, so the same event always
        // serializes to the same UID instead of a random one clients treat as a new event.
        let identity = [
            event.title.clone(),
            event.start.format("Y-m-d\\TH:i:sP"),
            event.end.format("Y-m-d\\TH:i:sP"),
            event.location.clone().unwrap_or_default(),
        ]
        .join("|");

        Ok(self
            .uuid_factory
            .name_based(UID_NAMESPACE)?
            .create(identity.as_bytes())?
            .to_rfc4122())
    }
}

fn format_date_lines(event: &CalendarEvent) -> Result<Vec<String>> {
    if event.all_day {
        // DTEND is exclusive for all-day events: the user-visible last day
        // must be incremented by one.
        let start = event.start.set_time(0, 0, 0, 0)?;
        let end = event.end.set_time(0, 0, 0, 0)?.modify("+1 day")?;

        return Ok(vec![
            format!("DTSTART;VALUE=DATE:{}", start.format("Ymd")),
            format!("DTEND;VALUE=DATE:{}", end.format("Ymd")),
        ]);
    }

    Ok(vec![
        format_timed_line("DTSTART", &event.start),
        format_timed_line("DTEND", &event.end),
    ])
}

/// A region time zone is serialized as local time anchored with `;TZID=`, so a recurring
/// local time (e.g. 09:00) stays fixed across DST instead of drifting by an hour. UTC,
/// abbreviations and fixed offsets have no DST transitions, so the lossless `...Z` form is kept.
fn format_timed_line(property: &str, dt: &DateTimeImmutable) -> String {
    let tz = dt.get_timezone();

    if is_region_zone(&tz) {
        return format!(
            "{property};TZID={}:{}",
            tz.get_name(),
            dt.format("Ymd\\THis")
        );
    }

    format!("{property}:{}", format_utc(dt))
}

fn format_vtimezones(event: &CalendarEvent) -> Vec<String> {
    let mut lines = Vec::new();
    for timezone in timezones(event) {
        lines.extend(format_vtimezone(&timezone, &event.start));
    }

    lines
}

fn timezones(event: &CalendarEvent) -> Vec<DateTimeZone> {
    if event.all_day {
        return Vec::new();
    }

    // `$timezones[$tz->getName()] = $tz`: one per name, in first-seen order.
    let mut timezones: Vec<DateTimeZone> = Vec::new();
    for tz in [event.start.get_timezone(), event.end.get_timezone()] {
        if is_region_zone(&tz) {
            match timezones.iter_mut().find(|t| t.get_name() == tz.get_name()) {
                Some(existing) => *existing = tz,
                None => timezones.push(tz),
            }
        }
    }

    timezones
}

fn is_region_zone(tz: &DateTimeZone) -> bool {
    // UTC, abbreviations and fixed offsets (e.g. "EST", "+02:00") have no DST transitions, so no VTIMEZONE is needed.
    tz.get_name() != "UTC" && tz.timezone_type() == 3
}

fn format_vtimezone(tz: &DateTimeZone, reference: &DateTimeImmutable) -> Vec<String> {
    let mut lines = vec![
        "BEGIN:VTIMEZONE".to_owned(),
        format!("TZID:{}", tz.get_name()),
    ];

    for rule in timezone_rules(tz, reference) {
        lines.extend(rule);
    }

    lines.push("END:VTIMEZONE".to_owned());

    lines
}

/// The STANDARD and DAYLIGHT rules in effect at `reference`. They start before it, as a rule doesn't apply to
/// the dates before its onset, and are repeated every year so the VTIMEZONE stays valid for open-ended recurrences.
///
/// A zone whose transitions php2rust-date refuses (a negative DST save)
/// gets no rule.
fn timezone_rules(tz: &DateTimeZone, reference: &DateTimeImmutable) -> Vec<Vec<String>> {
    // getTransitions() computes every year between the end of the time zone database and the requested range
    let ref_ts = reference
        .get_timestamp()
        .clamp(MIN_REFERENCE, MAX_REFERENCE);
    let Ok(Some(transitions)) = tz.get_transitions(ref_ts - TWO_YEARS, ref_ts + TWO_YEARS) else {
        return Vec::new();
    };
    let Some(first) = transitions.first() else {
        return Vec::new();
    };
    let kind_of = |transition: &Transition| {
        if transition.isdst {
            "DAYLIGHT"
        } else {
            "STANDARD"
        }
    };

    let mut onsets: Vec<Onset<'_>> = Vec::new();
    for pair in transitions.windows(2) {
        let [previous, transition] = pair else {
            continue;
        };
        let kind = kind_of(transition);
        let onset = Onset {
            kind,
            transition,
            previous,
            recurring: false,
        };
        match onsets.iter_mut().find(|onset| onset.kind == kind) {
            None => onsets.push(onset),
            Some(existing) if transition.ts <= ref_ts => *existing = onset,
            Some(existing) => {
                existing.recurring = transition.offset == existing.transition.offset;
            }
        }
    }

    let mut rules = Vec::new();
    if onsets.iter().all(|onset| onset.transition.ts > ref_ts) {
        // No transition before `reference`: the offset is the one in effect since the start of the period.
        rules.push(timezone_rule(kind_of(first), first, first, false));
    }
    rules.extend(onsets.iter().map(|onset| {
        timezone_rule(
            onset.kind,
            onset.transition,
            onset.previous,
            onset.recurring,
        )
    }));

    rules
}

/// The transition with which a rule starts (`$onsets` and `$recurring`).
struct Onset<'a> {
    kind: &'static str,
    transition: &'a Transition,
    previous: &'a Transition,
    recurring: bool,
}

fn timezone_rule(
    kind: &str,
    transition: &Transition,
    previous: &Transition,
    recurring: bool,
) -> Vec<String> {
    let onset = transition.ts + i64::from(previous.offset);

    let mut lines = vec![
        format!("BEGIN:{kind}"),
        format!("DTSTART:{}", gmdate("Ymd\\THis", onset)),
        format!("TZOFFSETFROM:{}", format_offset(previous.offset)),
        format!("TZOFFSETTO:{}", format_offset(transition.offset)),
        format!("TZNAME:{}", transition.abbr),
    ];

    if recurring {
        lines.push(format!("RRULE:{}", yearly_rule(onset)));
    }

    lines.push(format!("END:{kind}"));

    lines
}

/// `gmdate($format, $timestamp)`.
fn gmdate(format: &str, timestamp: i64) -> String {
    DateTimeImmutable::create_from_timestamp(timestamp).map_or_else(
        |_| String::new(),
        |d| d.set_timezone(&DateTimeZone::utc()).format(format),
    )
}

/// `(int) gmdate($format, $timestamp)`.
fn gmdate_int(format: &str, timestamp: i64) -> i64 {
    gmdate(format, timestamp).parse().unwrap_or_default()
}

fn yearly_rule(onset: i64) -> String {
    const DAYS: [&str; 7] = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];
    let day_of_month = gmdate_int("j", onset);
    let ordinal = if day_of_month + 7 > gmdate_int("t", onset) {
        -1
    } else {
        // (int) ceil($dayOfMonth / 7)
        (day_of_month + 6) / 7
    };
    let weekday = usize::try_from(gmdate_int("w", onset)).unwrap_or_default();

    format!(
        "FREQ=YEARLY;BYMONTH={};BYDAY={ordinal}{}",
        gmdate_int("n", onset),
        DAYS.get(weekday).copied().unwrap_or_default()
    )
}

fn format_offset(seconds: i32) -> String {
    let sign = if seconds < 0 { '-' } else { '+' };
    let seconds = seconds.unsigned_abs();

    format!("{sign}{:02}{:02}", seconds / 3600, seconds % 3600 / 60)
}

fn format_alarm(reminder: &CalendarReminder) -> Vec<String> {
    let description = if reminder.description.is_empty() {
        "Reminder"
    } else {
        &reminder.description
    };
    vec![
        "BEGIN:VALARM".to_owned(),
        "ACTION:DISPLAY".to_owned(),
        format!("TRIGGER:{}", format_trigger(reminder.minutes_before)),
        format!("DESCRIPTION:{}", escape(description)),
        "END:VALARM".to_owned(),
    ]
}

fn format_trigger(minutes_before: i64) -> String {
    if minutes_before % 10080 == 0 {
        return format!("-P{}W", minutes_before / 10080);
    }
    if minutes_before % 1440 == 0 {
        return format!("-P{}D", minutes_before / 1440);
    }
    if minutes_before % 60 == 0 {
        return format!("-PT{}H", minutes_before / 60);
    }

    format!("-PT{minutes_before}M")
}

fn format_utc(dt: &DateTimeImmutable) -> String {
    DateTimeImmutable::create_from_interface(dt)
        .set_timezone(&DateTimeZone::utc())
        .format("Ymd\\THis\\Z")
}

fn escape(text: &str) -> String {
    let text = text
        .replace('\\', "\\\\")
        .replace(',', "\\,")
        .replace(';', "\\;");

    text.replace("\r\n", "\\n").replace(['\r', '\n'], "\\n")
}

/// `mb_strcut($string, $start, $length, 'UTF-8')`: the bytes from
/// `start` for `length` bytes, both moved back to a character boundary.
fn mb_strcut(string: &str, start: usize, length: usize) -> &str {
    let boundary = |mut i: usize| {
        i = i.min(string.len());
        while !string.is_char_boundary(i) {
            i -= 1;
        }
        i
    };
    let from = boundary(start);
    let to = boundary(from.saturating_add(length));
    string.get(from..to).unwrap_or_default()
}

fn fold(line: &str) -> String {
    if line.len() <= 75 {
        return line.to_owned();
    }

    let mut result = mb_strcut(line, 0, 75).to_owned();
    let mut offset = result.len();

    while offset < line.len() {
        let chunk = mb_strcut(line, offset, 74);
        if chunk.is_empty() {
            break;
        }
        result.push_str(CRLF);
        result.push(' ');
        result.push_str(chunk);
        offset += chunk.len();
    }

    result
}
