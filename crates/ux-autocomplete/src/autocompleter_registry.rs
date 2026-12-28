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

use std::collections::HashMap;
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
    /// The route that serves each autocompleter, by alias.
    routes: HashMap<String, String>,
}

impl fmt::Debug for AutocompleterRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AutocompleterRegistry")
            .field("aliases", &self.get_autocompleter_names())
            .field("routes", &self.routes)
            .finish_non_exhaustive()
    }
}

impl AutocompleterRegistry {
    /// `new AutocompleterRegistry($autocompletersLocator, $routes)`: the
    /// locator's services, in its order, and the route that serves each
    /// autocompleter, by alias.
    #[must_use]
    pub fn new(
        autocompleters: Vec<(String, AutocompleterFactory)>,
        routes: HashMap<String, String>,
    ) -> Self {
        Self {
            autocompleters,
            routes,
        }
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

    /// `getAutocompleterRoute($alias)`: the only route that serves the
    /// autocompleter, or `None` when any route can serve it.
    #[must_use]
    pub fn get_autocompleter_route(&self, alias: &str) -> Option<&str> {
        self.routes.get(alias).map(String::as_str)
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
