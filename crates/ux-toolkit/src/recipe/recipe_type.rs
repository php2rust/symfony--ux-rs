//! `RecipeType`: whether a recipe is a component or a block.
//!
//! Upstream: symfony/ux-toolkit src/Recipe/RecipeType.php

/// `enum RecipeType: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecipeType {
    /// `Block = 'block'`.
    Block,
    /// `Component = 'component'`.
    Component,
}

impl RecipeType {
    /// `RecipeType::cases()`.
    pub const CASES: [Self; 2] = [Self::Block, Self::Component];

    /// `->value`.
    pub const fn value(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::Component => "component",
        }
    }

    /// `RecipeType::tryFrom($value)`.
    pub fn try_from_value(value: &str) -> Option<Self> {
        Self::CASES.into_iter().find(|case| case.value() == value)
    }
}
