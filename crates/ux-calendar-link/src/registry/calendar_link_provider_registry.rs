//! Port of src/Registry/CalendarLinkProviderRegistry.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/Registry/CalendarLinkProviderRegistry.php

#![expect(
    clippy::disallowed_types,
    reason = "providers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use crate::calendar_event::CalendarEvent;
use crate::calendar_link::CalendarLink;
use crate::exception::{Error, Result};
use crate::provider::calendar_link_provider_interface::CalendarLinkProviderInterface;

/// `CalendarLinkProviderRegistry::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\Registry\\CalendarLinkProviderRegistry";

/// A shared provider.
pub type SharedProvider = Arc<dyn CalendarLinkProviderInterface>;

/// `final class CalendarLinkProviderRegistry`.
#[derive(Debug, Clone, Default)]
pub struct CalendarLinkProviderRegistry {
    /// `array<string, CalendarLinkProviderInterface>`, in PHP's key order.
    providers: Vec<(String, SharedProvider)>,
}

impl CalendarLinkProviderRegistry {
    /// `new CalendarLinkProviderRegistry($providers)`.
    pub fn new(providers: impl IntoIterator<Item = SharedProvider>) -> Self {
        let mut registry = Self::default();
        for provider in providers {
            let name = provider.get_name().to_owned();
            match registry.providers.iter_mut().find(|(n, _)| *n == name) {
                Some(entry) => entry.1 = provider,
                None => registry.providers.push((name, provider)),
            }
        }
        registry
    }

    /// `has($name)`.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.providers.iter().any(|(n, _)| n == name)
    }

    /// `get($name)`.
    ///
    /// # Errors
    ///
    /// `UnknownProviderException`.
    pub fn get(&self, name: &str) -> Result<&SharedProvider> {
        self.providers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, p)| p)
            .ok_or_else(|| {
                let available: Vec<String> =
                    self.providers.iter().map(|(n, _)| n.clone()).collect();
                Error::unknown_provider(name, &available)
            })
    }

    /// `all()`.
    #[must_use]
    pub fn all(&self) -> &[(String, SharedProvider)] {
        &self.providers
    }

    /// `generate($event, $provider)`.
    ///
    /// # Errors
    ///
    /// `UnknownProviderException`, or the provider's exceptions.
    pub fn generate(&self, event: &CalendarEvent, provider: &str) -> Result<CalendarLink> {
        self.get(provider)?.generate(event)
    }

    /// `generateAll($event)`.
    ///
    /// # Errors
    ///
    /// The providers' exceptions.
    pub fn generate_all(&self, event: &CalendarEvent) -> Result<Vec<(String, CalendarLink)>> {
        self.providers
            .iter()
            .map(|(name, provider)| Ok((name.clone(), provider.generate(event)?)))
            .collect()
    }
}
