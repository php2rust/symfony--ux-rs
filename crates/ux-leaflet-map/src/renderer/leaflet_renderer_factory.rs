//! Port of `Symfony\UX\Map\Bridge\Leaflet\Renderer\LeafletRendererFactory`:
//! makes the Leaflet renderer for `leaflet://` DSNs.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-leaflet-map src/Renderer/LeafletRendererFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "renderers and services are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use symfony_ux_map::Error;
use symfony_ux_map::exception::unsupported_scheme_exception;
use symfony_ux_map::icon::ux_icon_renderer::UxIconRenderer;
use symfony_ux_map::renderer::abstract_renderer_factory::AbstractRendererFactory;
use symfony_ux_map::renderer::dsn::Dsn;
use symfony_ux_map::renderer::renderer_factory_interface::RendererFactoryInterface;
use symfony_ux_map::renderer::renderer_interface::RendererInterface;

use super::leaflet_renderer::LeafletRenderer;

/// `LeafletRendererFactory::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Bridge\\Leaflet\\Renderer\\LeafletRendererFactory";

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: &[&str] = &["leaflet"];

/// `final class LeafletRendererFactory extends AbstractRendererFactory`.
#[derive(Debug, Clone)]
pub struct LeafletRendererFactory {
    parent: AbstractRendererFactory,
}

impl LeafletRendererFactory {
    /// `new LeafletRendererFactory($stimulus, $uxIconRenderer)`.
    #[must_use]
    pub const fn new(stimulus: StimulusHelper, ux_icon_renderer: Arc<UxIconRenderer>) -> Self {
        Self {
            parent: AbstractRendererFactory::new(stimulus, ux_icon_renderer),
        }
    }
}

impl RendererFactoryInterface for LeafletRendererFactory {
    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn RendererInterface>, Error> {
        if !self.supports(dsn) {
            return Err(unsupported_scheme_exception::new(dsn));
        }

        Ok(Arc::new(LeafletRenderer::new(
            self.parent.stimulus.clone(),
            Arc::clone(&self.parent.ux_icon_renderer),
        )))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractRendererFactory::supports(dsn, SUPPORTED_SCHEMES)
    }
}
