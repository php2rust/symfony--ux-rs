//! The PHP classes the ported code asks about: `class_exists()` of the
//! classes a program declares here, and `get_parent_class()`.
//!
//! PHP knows every class its autoloader can load; Rust only knows the
//! classes a program declares ([`declare_class`]), such as the entity
//! classes it broadcasts.
//!
//! Upstream: none

use std::collections::HashSet;
use std::sync::{LazyLock, RwLock};

use php_value::Object;

/// The declared classes, by lower-case name.
static CLASSES: LazyLock<RwLock<HashSet<String>>> = LazyLock::new(|| RwLock::new(HashSet::new()));

/// The lookup key of a class name.
fn key(name: &str) -> String {
    name.trim_start_matches('\\').to_ascii_lowercase()
}

/// Declares the class `name`, for [`class_exists`].
pub fn declare_class(name: &str) {
    if let Ok(mut classes) = CLASSES.write() {
        classes.insert(key(name));
    }
}

/// `class_exists($name)`: a declared class.
#[must_use]
pub fn class_exists(name: &str) -> bool {
    CLASSES
        .read()
        .is_ok_and(|classes| classes.contains(&key(name)))
}

/// `get_parent_class($object)`: the parent its reflection gives, `None`
/// when it has none or is not described.
#[must_use]
pub fn get_parent_class(object: &Object) -> Option<String> {
    object
        .class_info()
        .and_then(|info| info.parents.first().cloned())
}
