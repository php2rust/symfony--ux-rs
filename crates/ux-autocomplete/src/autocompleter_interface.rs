//! Port of the autocompleter interfaces.
//!
//! `AutocompleterInterface`, `OptionsAwareAutocompleterInterface`,
//! `ExcludedValuesAwareAutocompleterInterface`,
//! `EntityAutocompleterInterface` and
//! `OptionsAwareEntityAutocompleterInterface` are the classes that have
//! an "autocomplete" endpoint.
//!
//! The options-aware interfaces are the `set_options()` methods: `None`
//! from them is a class that does not implement the interface. The
//! `getTranslationDomain()` method PHP finds with `method_exists()` is
//! [`EntityAutocompleterInterface::get_translation_domain`], `None` for
//! a class without it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/AutocompleterInterface.php src/OptionsAwareAutocompleterInterface.php src/ExcludedValuesAwareAutocompleterInterface.php src/EntityAutocompleterInterface.php src/OptionsAwareEntityAutocompleterInterface.php

#![expect(
    clippy::disallowed_types,
    reason = "autocompleters are services, shared (Arc) as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_value::{PhpArray, PhpString, Thrown, Value};
use php2rust_doctrine_orm::entity_repository::EntityRepository;
use php2rust_doctrine_orm::query_builder::QueryBuilder;

use crate::autocomplete_results::AutocompleteResults;
use crate::security::SecurityHelper;

/// `AutocompleterInterface::class`.
pub const AUTOCOMPLETER_INTERFACE: &str = "Symfony\\UX\\Autocomplete\\AutocompleterInterface";
/// `OptionsAwareAutocompleterInterface::class`.
pub const OPTIONS_AWARE_AUTOCOMPLETER_INTERFACE: &str =
    "Symfony\\UX\\Autocomplete\\OptionsAwareAutocompleterInterface";
/// `EntityAutocompleterInterface::class`.
pub const ENTITY_AUTOCOMPLETER_INTERFACE: &str =
    "Symfony\\UX\\Autocomplete\\EntityAutocompleterInterface";
/// `OptionsAwareEntityAutocompleterInterface::class`.
pub const OPTIONS_AWARE_ENTITY_AUTOCOMPLETER_INTERFACE: &str =
    "Symfony\\UX\\Autocomplete\\OptionsAwareEntityAutocompleterInterface";

/// `ExcludedValuesAwareAutocompleterInterface::class`.
pub const EXCLUDED_VALUES_AWARE_AUTOCOMPLETER_INTERFACE: &str =
    "Symfony\\UX\\Autocomplete\\ExcludedValuesAwareAutocompleterInterface";

/// `interface AutocompleterInterface`: results without Doctrine ORM.
pub trait AutocompleterInterface: Send + Sync + fmt::Debug {
    /// `fetchResults($query, $page)`.
    ///
    /// # Errors
    ///
    /// What the autocompleter throws.
    fn fetch_results(&self, query: &str, page: i64) -> Result<AutocompleteResults, Thrown>;

    /// `isGranted($security)`: whether the current user may see the
    /// results (not called without `SecurityBundle`).
    ///
    /// # Errors
    ///
    /// What the autocompleter throws.
    fn is_granted(&self, security: &SecurityHelper) -> Result<bool, Thrown>;

    /// `$this instanceof OptionsAwareAutocompleterInterface`.
    fn is_options_aware(&self) -> bool {
        false
    }

    /// `OptionsAwareAutocompleterInterface::setOptions($options)`; `None`
    /// for a class that does not implement it.
    fn set_options(&self, _options: PhpArray) -> Option<Result<(), Thrown>> {
        None
    }

    /// `$this instanceof ExcludedValuesAwareAutocompleterInterface`: the
    /// class can exclude some values (e.g. the already selected ones) from
    /// its results, before paginating them.
    fn is_excluded_values_aware(&self) -> bool {
        false
    }

    /// `ExcludedValuesAwareAutocompleterInterface::setExcludedValues($values)`,
    /// not called for a class that does not implement it.
    fn set_excluded_values(&self, _values: Vec<PhpString>) {}
}

/// `interface EntityAutocompleterInterface`: results from Doctrine ORM
/// entities.
pub trait EntityAutocompleterInterface: Send + Sync + fmt::Debug {
    /// `getEntityClass()`.
    ///
    /// # Errors
    ///
    /// What the autocompleter throws.
    fn get_entity_class(&self) -> Result<String, Thrown>;

    /// `createFilteredQueryBuilder($repository, $query)`.
    ///
    /// # Errors
    ///
    /// What the autocompleter or the ORM throws.
    fn create_filtered_query_builder(
        &self,
        repository: &Arc<EntityRepository>,
        query: &str,
    ) -> Result<QueryBuilder, Thrown>;

    /// `getLabel($entity)`.
    ///
    /// # Errors
    ///
    /// What the autocompleter throws.
    fn get_label(&self, entity: &Value) -> Result<String, Thrown>;

    /// `getValue($entity)`.
    ///
    /// # Errors
    ///
    /// What the autocompleter throws.
    fn get_value(&self, entity: &Value) -> Result<Value, Thrown>;

    /// `getAttributes($entity)`.
    ///
    /// # Errors
    ///
    /// What the autocompleter throws.
    fn get_attributes(&self, entity: &Value) -> Result<PhpArray, Thrown>;

    /// `isGranted($security)`.
    ///
    /// # Errors
    ///
    /// What the autocompleter throws.
    fn is_granted(&self, security: &SecurityHelper) -> Result<bool, Thrown>;

    /// `getGroupBy()`: `null`, a property path string or a callable.
    ///
    /// # Errors
    ///
    /// What the autocompleter throws.
    fn get_group_by(&self) -> Result<Value, Thrown>;

    /// `getTranslationDomain()` (`string|false|null`), when the class has
    /// the method (`method_exists()`).
    fn get_translation_domain(&self) -> Option<Result<Value, Thrown>> {
        None
    }

    /// `$this instanceof OptionsAwareEntityAutocompleterInterface`.
    fn is_options_aware(&self) -> bool {
        false
    }

    /// `OptionsAwareEntityAutocompleterInterface::setOptions($options)`;
    /// `None` for a class that does not implement it.
    fn set_options(&self, _options: PhpArray) -> Option<Result<(), Thrown>> {
        None
    }

    /// `$this instanceof ExcludedValuesAwareAutocompleterInterface`: the
    /// class can exclude some values (e.g. the already selected ones) from
    /// its results, before paginating them.
    fn is_excluded_values_aware(&self) -> bool {
        false
    }

    /// `ExcludedValuesAwareAutocompleterInterface::setExcludedValues($values)`,
    /// not called for a class that does not implement it.
    fn set_excluded_values(&self, _values: Vec<PhpString>) {}
}

/// `AutocompleterInterface|EntityAutocompleterInterface`.
#[derive(Debug, Clone)]
pub enum Autocompleter {
    /// An `AutocompleterInterface`.
    Generic(Arc<dyn AutocompleterInterface>),
    /// An `EntityAutocompleterInterface`.
    Entity(Arc<dyn EntityAutocompleterInterface>),
}

impl Autocompleter {
    /// `isGranted($security)`.
    ///
    /// # Errors
    ///
    /// What the autocompleter throws.
    pub fn is_granted(&self, security: &SecurityHelper) -> Result<bool, Thrown> {
        match self {
            Self::Generic(autocompleter) => autocompleter.is_granted(security),
            Self::Entity(autocompleter) => autocompleter.is_granted(security),
        }
    }

    /// `instanceof OptionsAware(Entity)AutocompleterInterface`.
    #[must_use]
    pub fn is_options_aware(&self) -> bool {
        match self {
            Self::Generic(autocompleter) => autocompleter.is_options_aware(),
            Self::Entity(autocompleter) => autocompleter.is_options_aware(),
        }
    }

    /// `setOptions($options)` of an options-aware autocompleter; `None`
    /// for one that is not.
    pub fn set_options(&self, options: PhpArray) -> Option<Result<(), Thrown>> {
        match self {
            Self::Generic(autocompleter) => autocompleter.set_options(options),
            Self::Entity(autocompleter) => autocompleter.set_options(options),
        }
    }

    /// `instanceof ExcludedValuesAwareAutocompleterInterface`.
    #[must_use]
    pub fn is_excluded_values_aware(&self) -> bool {
        match self {
            Self::Generic(autocompleter) => autocompleter.is_excluded_values_aware(),
            Self::Entity(autocompleter) => autocompleter.is_excluded_values_aware(),
        }
    }

    /// `setExcludedValues($values)`: the values to exclude, as returned in
    /// the "value" key of the results. Nothing for an autocompleter that is
    /// not aware of them.
    pub fn set_excluded_values(&self, values: Vec<PhpString>) {
        match self {
            Self::Generic(autocompleter) => autocompleter.set_excluded_values(values),
            Self::Entity(autocompleter) => autocompleter.set_excluded_values(values),
        }
    }
}
