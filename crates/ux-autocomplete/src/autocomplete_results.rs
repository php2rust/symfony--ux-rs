//! Port of `Symfony\UX\Autocomplete\AutocompleteResults`: one page of
//! results, with whether a next page exists and the option groups.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/AutocompleteResults.php

use php_value::PhpArray;

/// `final class AutocompleteResults`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AutocompleteResults {
    /// `$results`: `list<array{text: string, value: mixed}>`.
    pub results: Vec<PhpArray>,
    /// `$hasNextPage`.
    pub has_next_page: bool,
    /// `$optgroups`.
    pub optgroups: Vec<PhpArray>,
}

impl AutocompleteResults {
    /// `new AutocompleteResults($results, $hasNextPage, $optgroups)`.
    #[must_use]
    pub const fn new(
        results: Vec<PhpArray>,
        has_next_page: bool,
        optgroups: Vec<PhpArray>,
    ) -> Self {
        Self {
            results,
            has_next_page,
            optgroups,
        }
    }
}
