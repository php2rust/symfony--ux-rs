//! Port of src/Provider/IcsCalendarLinkProvider.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/Provider/IcsCalendarLinkProvider.php

use php_value::base64;

use crate::calendar_event::CalendarEvent;
use crate::calendar_link::CalendarLink;
use crate::exception::Result;
use crate::ics::ics_builder::IcsBuilder;
use crate::provider::calendar_link_provider_interface::CalendarLinkProviderInterface;

/// `IcsCalendarLinkProvider::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\Provider\\IcsCalendarLinkProvider";

/// `final class IcsCalendarLinkProvider`.
#[derive(Debug, Clone)]
pub struct IcsCalendarLinkProvider {
    ics_builder: IcsBuilder,
}

impl IcsCalendarLinkProvider {
    /// `new IcsCalendarLinkProvider($icsBuilder)`.
    #[must_use]
    pub const fn new(ics_builder: IcsBuilder) -> Self {
        Self { ics_builder }
    }
}

impl CalendarLinkProviderInterface for IcsCalendarLinkProvider {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn get_name(&self) -> &'static str {
        "ics"
    }

    fn get_label(&self) -> &'static str {
        "iCalendar (.ics)"
    }

    fn generate(&self, event: &CalendarEvent) -> Result<CalendarLink> {
        let ics = self.ics_builder.build(event)?;

        Ok(CalendarLink::new(
            self.get_name(),
            self.get_label(),
            format!(
                "data:text/calendar;charset=utf-8;base64,{}",
                base64::encode(ics.as_bytes())
            ),
        ))
    }
}
