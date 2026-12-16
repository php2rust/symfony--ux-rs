//! Port of `Symfony\UX\Native\Configuration\Rule`: the properties the
//! native apps apply to the URLs that match its patterns.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/Configuration/Rule.php

use php_value::{Key, PhpArray, Value};

/// `Rule::class`.
pub const CLASS: &str = "Symfony\\UX\\Native\\Configuration\\Rule";

/// `class Rule`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rule {
    /// `array<string> $patterns`, or null.
    pub patterns: Option<PhpArray>,
    /// `array<string, mixed> $properties`, or null.
    pub properties: Option<PhpArray>,
}

impl Rule {
    /// `new Rule($patterns, $properties)`.
    #[must_use]
    pub const fn new(patterns: Option<PhpArray>, properties: Option<PhpArray>) -> Self {
        Self {
            patterns,
            properties,
        }
    }

    /// `toArray()`: the patterns and the properties, without those that
    /// are null.
    #[must_use]
    pub fn to_array(&self) -> PhpArray {
        let mut array = PhpArray::new();
        if let Some(patterns) = &self.patterns {
            array.insert(Key::from("patterns"), Value::Array(patterns.clone()));
        }
        if let Some(properties) = &self.properties {
            array.insert(Key::from("properties"), Value::Array(properties.clone()));
        }
        array
    }
}
