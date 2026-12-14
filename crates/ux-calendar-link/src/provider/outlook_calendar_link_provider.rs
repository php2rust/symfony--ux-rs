//! Port of src/Provider/OutlookCalendarLinkProvider.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/Provider/OutlookCalendarLinkProvider.php

use crate::calendar_event::CalendarEvent;
use crate::calendar_link::CalendarLink;
use crate::exception::Result;
use crate::provider::abstract_outlook_calendar_link_provider;
use crate::provider::calendar_link_provider_interface::CalendarLinkProviderInterface;

/// `OutlookCalendarLinkProvider::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\Provider\\OutlookCalendarLinkProvider";

/// `final class OutlookCalendarLinkProvider extends AbstractOutlookCalendarLinkProvider`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OutlookCalendarLinkProvider;

impl OutlookCalendarLinkProvider {
    /// `getBaseUrl()`.
    #[must_use]
    pub const fn get_base_url() -> &'static str {
        "https://outlook.live.com/calendar/0/deeplink/compose"
    }
}

impl CalendarLinkProviderInterface for OutlookCalendarLinkProvider {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn get_name(&self) -> &'static str {
        "outlook"
    }

    fn get_label(&self) -> &'static str {
        "Outlook.com"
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
