//! Port of `Symfony\UX\Pagination\Navigation\NavigationMode`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Navigation/NavigationMode.php

/// `enum NavigationMode: string`: how the page links are laid out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum NavigationMode {
    /// `'sliding'`: a window around the current page, with the first and
    /// the last page.
    #[default]
    Sliding,
    /// `'fixed'`: blocks of pages.
    Fixed,
    /// `'full'`: every page.
    Full,
}

impl NavigationMode {
    /// The enum's class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Navigation\\NavigationMode";

    /// The case's value (`$mode->value`).
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Sliding => "sliding",
            Self::Fixed => "fixed",
            Self::Full => "full",
        }
    }

    /// The case's name (`$mode->name`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sliding => "Sliding",
            Self::Fixed => "Fixed",
            Self::Full => "Full",
        }
    }

    /// `NavigationMode::tryFrom($value)`.
    #[must_use]
    pub fn try_from_value(value: &str) -> Option<Self> {
        [Self::Sliding, Self::Fixed, Self::Full]
            .into_iter()
            .find(|mode| mode.value() == value)
    }
}
