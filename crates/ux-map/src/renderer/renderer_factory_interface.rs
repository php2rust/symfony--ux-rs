//! Port of the `Symfony\UX\Map\Renderer\RendererFactoryInterface`
//! interface.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Renderer/RendererFactoryInterface.php

#![expect(
    clippy::disallowed_types,
    reason = "a renderer is a shared service (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use super::dsn::Dsn;
use super::renderer_interface::RendererInterface;
use crate::error::Error;

/// `interface RendererFactoryInterface`.
pub trait RendererFactoryInterface: Send + Sync {
    /// `create($dsn)`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for a DSN the factory does not
    /// support, and the factory's other errors (`IncompleteDsnException`).
    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn RendererInterface>, Error>;

    /// `supports($dsn)`.
    fn supports(&self, dsn: &Dsn) -> bool;
}
