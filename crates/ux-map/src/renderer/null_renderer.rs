//! Port of `Symfony\UX\Map\Renderer\NullRenderer`: the renderer used
//! when no bridge is installed; it throws.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Renderer/NullRenderer.php

use php_value::PhpArray;

use super::renderer_interface::RendererInterface;
use crate::error::Error;
use crate::map::Map;

/// `\PHP_EOL` on the systems PHP's tests run on.
const PHP_EOL: &str = "\n";

/// `final class NullRenderer`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NullRenderer {
    available_bridges: Vec<String>,
}

impl NullRenderer {
    /// `new NullRenderer($availableBridges)`.
    #[must_use]
    pub const fn new(available_bridges: Vec<String>) -> Self {
        Self { available_bridges }
    }
}

impl RendererInterface for NullRenderer {
    fn render_map(&self, _map: &mut Map, _attributes: &PhpArray) -> Result<String, Error> {
        let mut message = String::from(
            "You must install at least one bridge package to use the Symfony UX Map component.",
        );
        if !self.available_bridges.is_empty() {
            let commands: Vec<String> = self
                .available_bridges
                .iter()
                .map(|name| format!("\"composer require {name}\""))
                .collect();
            message.push_str(PHP_EOL);
            message.push_str("Try running ");
            message.push_str(&commands.join(" or "));
            message.push('.');
        }

        Err(Error::logic(message))
    }

    fn to_php_string(&self) -> String {
        String::from("null://null")
    }
}
