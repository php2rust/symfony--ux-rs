//! Port of `Symfony\UX\Native\Navigation\HistoricalLocation`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/Navigation/HistoricalLocation.php

/// The navigation actions that Hotwire Native apps (1.2 or later) perform
/// instead of displaying a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HistoricalLocation {
    /// Dismisses the modal if there is one, otherwise goes back to the
    /// previous screen.
    Recede,
    /// Dismisses the modal if there is one, then reloads the visible
    /// screen.
    Refresh,
    /// Dismisses the modal if there is one, and does nothing else.
    Resume,
}

impl HistoricalLocation {
    /// `$location->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Recede => "recede",
            Self::Refresh => "refresh",
            Self::Resume => "resume",
        }
    }
}
