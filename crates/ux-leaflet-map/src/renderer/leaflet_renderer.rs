//! Port of `Symfony\UX\Map\Bridge\Leaflet\Renderer\LeafletRenderer`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-leaflet-map src/Renderer/LeafletRenderer.php

#![expect(
    clippy::disallowed_types,
    reason = "options and services are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::PhpArray;
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use symfony_ux_map::Error;
use symfony_ux_map::icon::ux_icon_renderer::UxIconRenderer;
use symfony_ux_map::map::Map;
use symfony_ux_map::map_options_interface::MapOptionsInterface;
use symfony_ux_map::renderer::abstract_renderer::{AbstractRenderer, MapRenderer};
use symfony_ux_map::renderer::renderer_interface::RendererInterface;

use crate::leaflet_options::LeafletOptions;

/// `final class LeafletRenderer extends AbstractRenderer`.
#[derive(Debug, Clone)]
pub struct LeafletRenderer {
    parent: AbstractRenderer,
}

impl LeafletRenderer {
    /// `new LeafletRenderer($stimulus, $uxIconRenderer)`.
    #[must_use]
    pub const fn new(stimulus: StimulusHelper, ux_icon_renderer: Arc<UxIconRenderer>) -> Self {
        Self {
            parent: AbstractRenderer::new(stimulus, ux_icon_renderer),
        }
    }
}

impl MapRenderer for LeafletRenderer {
    fn get_name(&self) -> &'static str {
        "leaflet"
    }

    fn get_provider_options(&self) -> PhpArray {
        PhpArray::new()
    }

    fn get_default_map_options(&self) -> Arc<dyn MapOptionsInterface> {
        Arc::new(LeafletOptions::default())
    }
}

impl RendererInterface for LeafletRenderer {
    fn render_map(&self, map: &mut Map, attributes: &PhpArray) -> Result<String, Error> {
        self.parent.render_map(self, map, attributes)
    }

    fn to_php_string(&self) -> String {
        String::from("leaflet://default")
    }
}
