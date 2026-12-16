//! Port of `Symfony\UX\Turbo\StreamSourceRendererInterface`: renders the
//! element that subscribes the page to Turbo Streams of a transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/StreamSourceRendererInterface.php

use php_value::{PhpArray, Value};

use crate::error::Result;

/// `StreamSourceRendererInterface::class`.
pub const CLASS: &str = "Symfony\\UX\\Turbo\\StreamSourceRendererInterface";

/// `interface StreamSourceRendererInterface`.
pub trait StreamSourceRendererInterface {
    /// `render($topics, $options)`: `topics` is a string, an object or an
    /// array of them.
    ///
    /// # Errors
    ///
    /// What the renderer throws.
    fn render(&self, topics: &Value, options: &PhpArray) -> Result<String>;
}
