//! Port of the `Symfony\UX\Map\Renderer\RendererInterface` interface.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Renderer/RendererInterface.php

use std::any::Any;
use std::fmt::Debug;

use php_value::PhpArray;

use crate::error::Error;
use crate::map::Map;

/// `interface RendererInterface extends \Stringable`.
pub trait RendererInterface: Any + Debug + Send + Sync {
    /// `renderMap($map, $attributes)`: `$attributes` is an array of HTML
    /// attributes (`array<string, string|bool>`).
    ///
    /// # Errors
    ///
    /// What the renderer throws.
    fn render_map(&self, map: &mut Map, attributes: &PhpArray) -> Result<String, Error>;

    /// `__toString()`.
    fn to_php_string(&self) -> String;
}
