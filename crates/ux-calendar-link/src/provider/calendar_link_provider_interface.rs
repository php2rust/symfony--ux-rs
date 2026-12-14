//! Port of src/Provider/CalendarLinkProviderInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/Provider/CalendarLinkProviderInterface.php

use std::fmt;

use crate::calendar_event::CalendarEvent;
use crate::calendar_link::CalendarLink;
use crate::exception::Result;

/// `CalendarLinkProviderInterface::class`.
pub const INTERFACE: &str = "Symfony\\UX\\CalendarLink\\Provider\\CalendarLinkProviderInterface";

/// Produces an "Add to calendar" [`CalendarLink`] for a given target
/// (Google Calendar, Outlook, .ics file, ...).
///
/// Implementations are registered as services tagged
/// `ux_calendar_link.provider` and picked up by the
/// [`crate::registry::calendar_link_provider_registry::CalendarLinkProviderRegistry`].
pub trait CalendarLinkProviderInterface: fmt::Debug + Send + Sync {
    /// The PHP class of the provider.
    fn class(&self) -> &'static str;

    /// Returns the unique machine name identifying this provider (e.g.
    /// "google", "outlook", "ics").
    ///
    /// The name is the key used to select a provider in Twig and in the
    /// registry.
    fn get_name(&self) -> &'static str;

    /// Returns a human-readable label suitable for display in UI (e.g.
    /// "Google Calendar").
    fn get_label(&self) -> &'static str;

    /// Builds a [`CalendarLink`] for the given event according to this
    /// provider's URL scheme.
    ///
    /// # Errors
    ///
    /// The provider's exceptions.
    fn generate(&self, event: &CalendarEvent) -> Result<CalendarLink>;
}
