//! Port of `Symfony\UX\Icons\IconRendererInterface`.
//!
//! Upstream: symfony/ux-icons src/IconRendererInterface.php

use php_value::PhpArray;

use crate::exception::Error;

/// `IconRendererInterface`.
pub trait IconRendererInterface: Send + Sync {
    /// `renderIcon($name, $attributes)`: the `<svg>` markup.
    ///
    /// # Errors
    ///
    /// `IconNotFoundException` when no registry has the icon.
    fn render_icon(&self, name: &str, attributes: &PhpArray) -> Result<String, Error>;
}
