//! Port of `Symfony\UX\Css\Engine\Utility` (internal).
//!
//! Upstream: symfony/ux-css src/Engine/Utility.php

use php_value::Value;

/// `Utility`.
#[derive(Debug, Clone)]
pub struct Utility {
    /// `$property`.
    pub property: String,
    /// `$className`.
    pub class_name: Option<String>,
    /// `$shorthands`.
    pub shorthands: Vec<String>,
    /// `$values`: a token category, a list, a map of aliases, a type or a
    /// probed function.
    pub values: Value,
    /// `$layer`.
    pub layer: Option<String>,
}
