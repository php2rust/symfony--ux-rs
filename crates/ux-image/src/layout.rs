//! `Layout`: how an image sizes itself in the page.
//!
//! Upstream: symfony/ux-image src/Layout.php

/// `enum Layout: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// `case Fixed`.
    Fixed,
    /// `case Constrained`.
    Constrained,
    /// `case FullWidth`.
    FullWidth,
}

impl Layout {
    /// `Layout::cases()`.
    pub const CASES: [Self; 3] = [Self::Fixed, Self::Constrained, Self::FullWidth];

    /// `->value`.
    pub const fn value(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Constrained => "constrained",
            Self::FullWidth => "full-width",
        }
    }

    /// `Layout::tryFrom($value)`.
    pub fn try_from_value(value: &str) -> Option<Self> {
        Self::CASES
            .into_iter()
            .find(|layout| layout.value() == value)
    }
}
