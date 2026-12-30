<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Calendar Link

Private workspace crate: a port of `symfony/ux-calendar-link` v3.9.1 (`28e9f3f0`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

"Add to calendar" links for Google Calendar, Outlook.com, Office 365
and iCalendar (`.ics`, as a `data:` URI), from a `CalendarEvent`, in
Rust and in Twig templates (`ux_calendar_link()`, `ux_calendar_links()`).
The package has no JavaScript.

```rust
use php_date::{DateTimeImmutable, DateTimeZone};
use symfony_ux_calendar_link::calendar_event::{CalendarEvent, EventOptions};
use symfony_ux_calendar_link::provider::calendar_link_provider_interface::CalendarLinkProviderInterface as _;
use symfony_ux_calendar_link::provider::google_calendar_link_provider::GoogleCalendarLinkProvider;

let utc = DateTimeZone::utc();
let start = DateTimeImmutable::new("2026-05-14 09:00", Some(&utc)).unwrap();
let end = DateTimeImmutable::new("2026-05-14 10:00", Some(&utc)).unwrap();
let event = CalendarEvent::new("Demo", &start, &end, EventOptions::default()).unwrap();
let link = GoogleCalendarLinkProvider.generate(&event).unwrap();
assert!(link.url.contains("dates=20260514T090000Z%2F20260514T100000Z"));
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `CalendarEvent` (title and date checks, `createFromInterface()` copies), `CalendarReminder::before()`, `CalendarRecurrence` factories (`RRULE`, `UNTIL` in UTC) | `src/CalendarEvent.php`, `src/CalendarReminder.php`, `src/CalendarRecurrence.php` | CalendarEventTest (3), CalendarReminderTest (4), CalendarRecurrenceTest (3) |
| `IcsBuilder::build()`: the VCALENDAR text, UIDs (explicit, or UUIDv5 through the `UuidFactory`), `DTSTAMP` from the clock, all-day dates, `;TZID=` local times with a VTIMEZONE (yearly STANDARD/DAYLIGHT rules from `getTransitions()`) for identifier zones, UTC for fixed offsets and abbreviations, escaping, reminders (`VALARM`), 75-octet folding (`mb_strcut()`) | `src/Ics/IcsBuilder.php` | IcsBuilderTest (23) |
| The Google, Outlook.com, Office 365 and ICS providers (`http_build_query(..., PHP_QUERY_RFC3986)`, base64 `data:` URI) | `src/Provider/*.php` | GoogleCalendarLinkProviderTest (3), OutlookCalendarLinkProviderTest (2), Office365CalendarLinkProviderTest (2), IcsCalendarLinkProviderTest (1) |
| `CalendarLinkProviderRegistry`, `UnknownProviderException`'s message, the Twig extension and runtime | `src/Registry`, `src/Exception`, `src/Twig` | BundleIntegrationTest (4: the registry, the `clock` service, both Twig functions) |
| `UXCalendarLinkBundle` and `config/services.php`; the run-time services of a booted container (`dependency_injection::service_objects`) | `src/UXCalendarLinkBundle.php`, `config/services.php` | BundleIntegrationTest; `kernel_recorded` (the compiled container of upstream's `TestKernel` equals PHP's) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| The bundle's path | `dirname(__DIR__)` of the installed package | `vendor://symfony/ux-calendar-link` | the port has no package directory on disk |
| Named arguments (`new CalendarEvent(title: ..., allDay: true)`, `CalendarReminder::before(hours: 2)`, `CalendarRecurrence::weekly(count: 10)`) | named arguments | the structs `EventOptions`, `Before` and `Repeat`, with `Default` | Rust has no named arguments |
| `isRegionZone()` | `'UTC' !== $tz->getName() && false !== $tz->getLocation()` | `timezone_type() == 3` and a name other than `UTC` | PHP's `getLocation()` is `false` exactly for zones that are not identifiers; the port has no location data |
| The VTIMEZONE of a zone with a negative DST save (Morocco, Ireland, Namibia) | its rules | no rule | php2rust-date refuses `getTransitions()` there (its database gives the DST flags the other way round) |
| `IcsBuilder`'s `?UuidFactory $uuidFactory` | a `UuidFactory` or a subclass | `AnyUuidFactory`: a `UuidFactory` or a `MockUuidFactory` | symfony-uid ports the two classes as two types |
| `CalendarEvent` as a PHP value (for templates) | every public property | all but `recurrence`, `reminders` and `uid` | templates of the tests read none; their objects are no PHP values here |
| The test kernel's cache and log directories | `sys_get_temp_dir().'/ux-calendar-link/'.spl_object_hash($this)` | `ROOT/cache` and `ROOT/log`, one kernel at a time | the recording writes them as `ROOT/cache` and `ROOT/log` |
