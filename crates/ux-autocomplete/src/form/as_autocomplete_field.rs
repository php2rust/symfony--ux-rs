//! Port of `Symfony\UX\Autocomplete\Form\AsAutocompleteField` and its
//! subclass `AsEntityAutocompleteField`: the class attributes that expose
//! a form type through the autocomplete route.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Form/AsAutocompleteField.php src/Form/AsEntityAutocompleteField.php

use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

/// `AsAutocompleteField::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\Form\\AsAutocompleteField";

/// `AsEntityAutocompleteField::class`.
pub const ENTITY_CLASS: &str = "Symfony\\UX\\Autocomplete\\Form\\AsEntityAutocompleteField";

/// Which of the two attribute classes an attribute is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// `#[AsAutocompleteField]`.
    Choice,
    /// `#[AsEntityAutocompleteField]`.
    Entity,
}

impl Kind {
    /// The attribute's class name.
    #[must_use]
    pub const fn class(self) -> &'static str {
        match self {
            Self::Choice => CLASS,
            Self::Entity => ENTITY_CLASS,
        }
    }
}

/// `#[\Attribute(\Attribute::TARGET_CLASS)] class AsAutocompleteField`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsAutocompleteField {
    alias: Option<String>,
    route: String,
}

impl Default for AsAutocompleteField {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl AsAutocompleteField {
    /// `new AsAutocompleteField($alias, $route)`; the route defaults to
    /// `ux_autocomplete`.
    #[must_use]
    pub fn new(alias: Option<&str>, route: Option<&str>) -> Self {
        Self {
            alias: alias.map(str::to_owned),
            route: route.unwrap_or("ux_autocomplete").to_owned(),
        }
    }

    /// `getAlias()`.
    #[must_use]
    pub fn get_alias(&self) -> Option<&str> {
        self.alias.as_deref()
    }

    /// `getRoute()`.
    #[must_use]
    pub fn get_route(&self) -> &str {
        &self.route
    }

    /// `AsAutocompleteField::shortName($class)`: the class name without
    /// its namespace, in snake case.
    #[must_use]
    pub fn short_name(class: &str) -> String {
        // `if ($pos = (int) strrpos(...))`: a backslash at 0 is kept.
        let class = match class.rfind('\\') {
            Some(pos) if pos > 0 => &class[pos + 1..],
            _ => class,
        };
        // `preg_replace('/([a-z])([A-Z])/', '$1_$2', ...)`: the upper-case
        // letter of a match never starts the next one.
        let mut snake = String::with_capacity(class.len() + 4);
        let mut previous_lower = false;
        for c in class.chars() {
            if previous_lower && c.is_ascii_uppercase() {
                snake.push('_');
            }
            previous_lower = c.is_ascii_lowercase();
            snake.push(c);
        }
        snake.to_ascii_lowercase()
    }

    /// `AsAutocompleteField::getInstance($class)` (with `static` the
    /// attribute class of `kind`): the attribute of the class, `None`
    /// without one. Subclass attributes do not count, as
    /// `getAttributes()` matches the exact name.
    #[must_use]
    pub fn get_instance(kind: Kind, class: &str) -> Option<Self> {
        CLASS_ATTRIBUTES
            .read()
            .ok()
            .and_then(|classes| classes.get(&(key(class), kind)).cloned())
    }
}

/// The attributes of the classes a program declares, by lower-case class
/// name and kind: PHP reads them by reflection, Rust only knows the ones
/// declared with [`declare_class_attribute`].
static CLASS_ATTRIBUTES: LazyLock<RwLock<HashMap<(String, Kind), AsAutocompleteField>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// The lookup key of a class name.
fn key(class: &str) -> String {
    class.trim_start_matches('\\').to_ascii_lowercase()
}

/// Declares that the class `class` has the attribute `attribute` of
/// kind `kind`, replacing an earlier declaration.
pub fn declare_class_attribute(class: &str, kind: Kind, attribute: AsAutocompleteField) {
    if let Ok(mut classes) = CLASS_ATTRIBUTES.write() {
        classes.insert((key(class), kind), attribute);
    }
}
