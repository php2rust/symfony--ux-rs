//! Port of `Symfony\UX\Map\Renderer\Renderer`: makes renderers from
//! DSNs with the first factory that supports each.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Renderer/Renderer.php

#![expect(
    clippy::disallowed_types,
    reason = "renderers and factories are shared services (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_value::PhpString;

use super::dsn::Dsn;
use super::renderer_factory_interface::RendererFactoryInterface;
use super::renderer_interface::RendererInterface;
use super::renderers::Renderers;
use crate::error::Error;
use crate::exception::unsupported_scheme_exception;

/// `Renderer::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Renderer\\Renderer";

/// `final class Renderer`.
#[derive(Clone)]
pub struct Renderer {
    factories: Vec<Arc<dyn RendererFactoryInterface>>,
}

impl fmt::Debug for Renderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Renderer")
            .field("factories", &self.factories.len())
            .finish()
    }
}

impl Renderer {
    /// `new Renderer($factories)`.
    #[must_use]
    pub const fn new(factories: Vec<Arc<dyn RendererFactoryInterface>>) -> Self {
        Self { factories }
    }

    /// `fromStrings($dsns)`.
    ///
    /// # Errors
    ///
    /// The errors of [`Renderer::from_string`] and of `new Renderers()`.
    #[expect(clippy::wrong_self_convention, reason = "upstream\'s method name")]
    pub fn from_strings<N, D>(
        &self,
        dsns: impl IntoIterator<Item = (N, D)>,
    ) -> Result<Renderers, Error>
    where
        N: Into<PhpString>,
        D: Into<PhpString>,
    {
        let mut renderers = Vec::new();
        for (name, dsn) in dsns {
            renderers.push((name.into(), self.from_string(dsn)?));
        }

        Renderers::new(renderers)
    }

    /// `fromString($dsn)`.
    ///
    /// # Errors
    ///
    /// `Dsn`'s errors and those of [`Renderer::from_dsn_object`].
    #[expect(clippy::wrong_self_convention, reason = "upstream\'s method name")]
    pub fn from_string(
        &self,
        dsn: impl Into<PhpString>,
    ) -> Result<Arc<dyn RendererInterface>, Error> {
        self.from_dsn_object(&Dsn::new(dsn)?)
    }

    /// `fromDsnObject($dsn)`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` when no factory supports the DSN, and
    /// the factory's errors.
    #[expect(clippy::wrong_self_convention, reason = "upstream\'s method name")]
    pub fn from_dsn_object(&self, dsn: &Dsn) -> Result<Arc<dyn RendererInterface>, Error> {
        for factory in &self.factories {
            if factory.supports(dsn) {
                return factory.create(dsn);
            }
        }

        Err(unsupported_scheme_exception::new(dsn))
    }
}
