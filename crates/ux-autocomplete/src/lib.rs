//! Port of `symfony/ux-autocomplete`: the autocomplete form types,
//! their autocompleters and the JSON endpoint behind them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod autocomplete_bundle;
pub mod autocomplete_results;
pub mod autocomplete_results_executor;
pub mod autocompleter_interface;
pub mod autocompleter_registry;
pub mod checksum;
pub mod config;
pub mod controller;
pub mod dependency_injection;
pub mod doctrine;
pub mod form;
pub mod security;
pub mod url_generator;

pub use autocomplete_bundle::AutocompleteBundle;
pub use autocomplete_results::AutocompleteResults;
pub use autocomplete_results_executor::AutocompleteResultsExecutor;
pub use autocompleter_interface::{
    Autocompleter, AutocompleterInterface, EntityAutocompleterInterface,
};
pub use autocompleter_registry::AutocompleterRegistry;
