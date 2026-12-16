//! Port of `Symfony\UX\Autocomplete\AutocompleterRegistry`: the
//! autocompleters by alias.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/AutocompleterRegistry.php

#![expect(
    clippy::disallowed_types,
    reason = "the locator's factories are shared (Arc)"
)]

use std::fmt;
use std::sync::Arc;

use php_value::Thrown;

use crate::autocompleter_interface::Autocompleter;

/// `AutocompleterRegistry::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\AutocompleterRegistry";

/// What makes the autocompleter of one alias (the service locator's
/// factory).
pub type AutocompleterFactory = Arc<dyn Fn() -> Result<Autocompleter, Thrown> + Send + Sync>;

/// `final class AutocompleterRegistry`: a service locator of
/// autocompleters.
#[derive(Clone, Default)]
pub struct AutocompleterRegistry {
    autocompleters: Vec<(String, AutocompleterFactory)>,
}

impl fmt::Debug for AutocompleterRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AutocompleterRegistry")
            .field("aliases", &self.get_autocompleter_names())
            .finish()
    }
}

impl AutocompleterRegistry {
    /// `new AutocompleterRegistry($autocompletersLocator)`: the locator's
    /// services, in its order.
    #[must_use]
    pub fn new(autocompleters: Vec<(String, AutocompleterFactory)>) -> Self {
        Self { autocompleters }
    }

    /// `getAutocompleter($alias)`: `None` for an unknown alias.
    ///
    /// # Errors
    ///
    /// What making the autocompleter throws.
    pub fn get_autocompleter(&self, alias: &str) -> Result<Option<Autocompleter>, Thrown> {
        self.autocompleters
            .iter()
            .find(|(name, _)| name == alias)
            .map(|(_, factory)| factory())
            .transpose()
    }

    /// `getAutocompleterNames()`.
    #[must_use]
    pub fn get_autocompleter_names(&self) -> Vec<String> {
        self.autocompleters
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    }
}
