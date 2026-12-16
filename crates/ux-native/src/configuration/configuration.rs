//! Port of `Symfony\UX\Native\Configuration\Configuration`: the
//! settings and the rules of a path configuration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/Configuration/Configuration.php

use php_value::{Key, PhpArray, Value};

use super::rule::Rule;

/// `Configuration::class`.
pub const CLASS: &str = "Symfony\\UX\\Native\\Configuration\\Configuration";

/// `class Configuration`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Configuration {
    /// `?array<string, mixed> $settings`.
    pub settings: Option<PhpArray>,
    /// `?array<Rule> $rules`, as a list.
    pub rules: Option<Vec<Rule>>,
}

impl Configuration {
    /// `new Configuration($settings, $rules)`.
    #[must_use]
    pub const fn new(settings: Option<PhpArray>, rules: Option<Vec<Rule>>) -> Self {
        Self { settings, rules }
    }

    /// `toArray()`: the settings and the rules (each `Rule::toArray()`),
    /// without those that are null.
    #[must_use]
    pub fn to_array(&self) -> PhpArray {
        let mut array = PhpArray::new();
        if let Some(settings) = &self.settings {
            array.insert(Key::from("settings"), Value::Array(settings.clone()));
        }
        if let Some(rules) = &self.rules {
            array.insert(
                Key::from("rules"),
                Value::Array(PhpArray::list(
                    rules.iter().map(|rule| Value::Array(rule.to_array())),
                )),
            );
        }
        array
    }
}
