//! Port of `Symfony\UX\Map\Icon\UxIconRenderer`: renders a UX icon.
//!
//! It renders the `<svg>` for a marker, through symfony/ux-icons when it
//! is installed. The markers of a map mostly share an icon, so each rendering is kept.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Icon/UxIconRenderer.php

#![expect(
    clippy::disallowed_types,
    reason = "the renderer is a shared service (Arc), as PHP shares objects"
)]

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::serialize::serialize;
use php_value::{Key, PhpArray, Value};
use symfony_ux_icons::icon_renderer_interface::IconRendererInterface;

use crate::error::Error;

/// `UxIconRenderer::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Icon\\UxIconRenderer";

/// `class UxIconRenderer`.
pub struct UxIconRenderer {
    renderer: Option<Arc<dyn IconRendererInterface>>,
    rendered: Mutex<HashMap<Vec<u8>, String>>,
}

impl fmt::Debug for UxIconRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UxIconRenderer")
            .field("renderer", &self.renderer.is_some())
            .finish_non_exhaustive()
    }
}

impl UxIconRenderer {
    /// `new UxIconRenderer($renderer)`.
    #[must_use]
    pub fn new(renderer: Option<Arc<dyn IconRendererInterface>>) -> Self {
        Self {
            renderer,
            rendered: Mutex::new(HashMap::new()),
        }
    }

    /// `render($name, $attributes)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` when symfony/ux-icons is not installed, and what
    /// the icon renderer throws.
    pub fn render(&self, name: &str, attributes: &PhpArray) -> Result<String, Error> {
        let Some(renderer) = &self.renderer else {
            return Err(Error::new(
                "LogicException",
                "You cannot use an UX Icon as the \"UX Icons\" package is not installed. Try running \"composer require symfony/ux-icons\" to install it.",
            ));
        };
        // Markers of a map overwhelmingly share the same icon, so the same SVG
        // was rebuilt once per marker.
        let mut key = format!("{name}|").into_bytes();
        key.extend_from_slice(serialize(&Value::Array(attributes.clone())).as_bytes());
        if let Some(svg) = self.lock().get(&key) {
            return Ok(svg.clone());
        }
        let mut all = PhpArray::new();
        all.insert("xmlns", Value::from("http://www.w3.org/2000/svg"));
        for (k, v) in attributes.iter() {
            match k {
                Key::Int(_) => {
                    let _key = all.push(v.clone());
                }
                Key::Str(_) => all.insert(k.clone(), v.clone()),
            }
        }
        let svg = renderer
            .render_icon(name, &all)
            .map_err(|e| Error::new(e.class(), e.message()))?;
        self.lock().insert(key, svg.clone());
        Ok(svg)
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "a cache that a panic left half-written is still a valid cache"
    )]
    fn lock(&self) -> MutexGuard<'_, HashMap<Vec<u8>, String>> {
        self.rendered.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
