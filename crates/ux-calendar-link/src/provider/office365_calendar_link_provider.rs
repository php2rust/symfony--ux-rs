//! Port of src/Provider/Office365CalendarLinkProvider.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/Provider/Office365CalendarLinkProvider.php

use crate::calendar_event::CalendarEvent;
use crate::calendar_link::CalendarLink;
use crate::exception::Result;
use crate::provider::abstract_outlook_calendar_link_provider;
use crate::provider::calendar_link_provider_interface::CalendarLinkProviderInterface;

/// `Office365CalendarLinkProvider::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\Provider\\Office365CalendarLinkProvider";

/// `final class Office365CalendarLinkProvider extends AbstractOutlookCalendarLinkProvider`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Office365CalendarLinkProvider;

impl Office365CalendarLinkProvider {
    /// `getBaseUrl()`.
    #[must_use]
    pub const fn get_base_url() -> &'static str {
        "https://outlook.office.com/calendar/0/deeplink/compose"
    }
}

impl CalendarLinkProviderInterface for Office365CalendarLinkProvider {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn get_name(&self) -> &'static str {
        "office365"
    }

    fn get_label(&self) -> &'static str {
        "Office 365"
    }

    fn generate(&self, event: &CalendarEvent) -> Result<CalendarLink> {
        Ok(abstract_outlook_calendar_link_provider::generate(
            self.get_name(),
            self.get_label(),
            Self::get_base_url(),
            event,
        ))
    }
}
