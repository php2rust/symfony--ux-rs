//! Port of `Symfony\UX\Map\Renderer\NullRendererFactory`: makes the
//! [`NullRenderer`] for `null://` DSNs.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Renderer/NullRendererFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "a renderer is a shared service (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use super::dsn::Dsn;
use super::null_renderer::NullRenderer;
use super::renderer_factory_interface::RendererFactoryInterface;
use super::renderer_interface::RendererInterface;
use crate::error::Error;
use crate::exception::unsupported_scheme_exception;

/// `NullRendererFactory::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Renderer\\NullRendererFactory";

/// `final class NullRendererFactory`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NullRendererFactory {
    available_bridges: Vec<String>,
}

impl NullRendererFactory {
    /// `new NullRendererFactory($availableBridges)`.
    #[must_use]
    pub const fn new(available_bridges: Vec<String>) -> Self {
        Self { available_bridges }
    }
}

impl RendererFactoryInterface for NullRendererFactory {
    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn RendererInterface>, Error> {
        if !self.supports(dsn) {
            return Err(unsupported_scheme_exception::new(dsn));
        }

        Ok(Arc::new(NullRenderer::new(self.available_bridges.clone())))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        dsn.get_scheme().as_bytes() == b"null"
    }
}
