//! `RecipeDependency`: a recipe that another recipe needs.
//!
//! Upstream: symfony/ux-toolkit src/Dependency/RecipeDependency.php

use std::fmt;

/// `class RecipeDependency`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeDependency {
    /// `$name`.
    pub name: String,
}

impl RecipeDependency {
    /// `new RecipeDependency($name)`.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    /// `toDebug()`.
    pub fn to_debug(&self) -> String {
        format!("Recipe \"{self}\"")
    }
}

impl fmt::Display for RecipeDependency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}
