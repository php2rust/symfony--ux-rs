//! Port of `Symfony\UX\Map\Renderer\Renderers`: named renderers; a map
//! picks one by its renderer name, or gets the first.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Renderer/Renderers.php

#![expect(
    clippy::disallowed_types,
    reason = "renderers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{PhpArray, PhpString};

use super::renderer_interface::RendererInterface;
use crate::error::Error;
use crate::map::Map;

/// `Renderers::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Renderer\\Renderers";

/// `final class Renderers`.
#[derive(Debug, Clone)]
pub struct Renderers {
    /// `$this->renderers`, in insertion order (a later renderer of the
    /// same name replaces the earlier one in place).
    renderers: Vec<(PhpString, Arc<dyn RendererInterface>)>,
    default: Arc<dyn RendererInterface>,
}

impl Renderers {
    /// `new Renderers($renderers)`.
    ///
    /// # Errors
    ///
    /// `LogicException` without renderers.
    pub fn new(
        renderers: impl IntoIterator<Item = (PhpString, Arc<dyn RendererInterface>)>,
    ) -> Result<Self, Error> {
        let mut default: Option<Arc<dyn RendererInterface>> = None;
        let mut named: Vec<(PhpString, Arc<dyn RendererInterface>)> = Vec::new();
        for (name, renderer) in renderers {
            if default.is_none() {
                default = Some(Arc::clone(&renderer));
            }
            if let Some(slot) = named.iter_mut().find(|(n, _)| *n == name) {
                slot.1 = renderer;
            } else {
                named.push((name, renderer));
            }
        }

        let Some(default) = default else {
            return Err(Error::logic(format!(
                "\"{CLASS}\" must have at least one renderer configured."
            )));
        };

        Ok(Self {
            renderers: named,
            default,
        })
    }

    /// `$this->default`: the first renderer.
    #[must_use]
    pub fn default_renderer(&self) -> &Arc<dyn RendererInterface> {
        &self.default
    }

    /// `$this->renderers`, by name.
    #[must_use]
    pub fn renderers(&self) -> &[(PhpString, Arc<dyn RendererInterface>)] {
        &self.renderers
    }

    fn names(&self) -> Vec<String> {
        self.renderers
            .iter()
            .map(|(name, _)| name.to_string_lossy().into_owned())
            .collect()
    }
}

impl RendererInterface for Renderers {
    fn render_map(&self, map: &mut Map, attributes: &PhpArray) -> Result<String, Error> {
        let renderer = match map.get_renderer_name().filter(|name| truthy(name)) {
            Some(renderer_name) => {
                let Some((_, named)) = self
                    .renderers
                    .iter()
                    .find(|(name, _)| name == renderer_name)
                else {
                    return Err(Error::logic(format!(
                        "The \"{}\" renderer does not exist (available renderers: \"{}\").",
                        renderer_name.to_string_lossy(),
                        self.names().join("\", \"")
                    )));
                };
                Arc::clone(named)
            }
            None => Arc::clone(&self.default),
        };

        renderer.render_map(map, attributes)
    }

    fn to_php_string(&self) -> String {
        self.names().join(", ")
    }
}

/// A string's truthiness: `''` and `'0'` are false.
fn truthy(value: &PhpString) -> bool {
    !matches!(value.as_bytes(), b"" | b"0")
}
