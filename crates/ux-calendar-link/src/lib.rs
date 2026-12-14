//! Port of symfony/ux-calendar-link v3.6.0: "Add to calendar" links for
//! Google Calendar, Outlook.com, Office 365 and iCalendar (.ics) files,
//! in Twig templates. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod calendar_event;
pub mod calendar_link;
pub mod calendar_recurrence;
pub mod calendar_reminder;
pub mod config;
pub mod dependency_injection;
pub mod exception;
pub mod ics;
pub mod provider;
pub mod registry;
pub mod twig;
pub mod ux_calendar_link_bundle;

pub use dependency_injection::register_classes;
