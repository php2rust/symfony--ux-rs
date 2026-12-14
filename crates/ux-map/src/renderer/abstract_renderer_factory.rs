//! Port of `Symfony\UX\Map\Renderer\AbstractRendererFactory`: what the
//! bridges' renderer factories share.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Renderer/AbstractRendererFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "the services are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::PhpString;
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;

use super::dsn::Dsn;
use crate::error::{Error, INCOMPLETE_DSN_EXCEPTION};
use crate::icon::ux_icon_renderer::UxIconRenderer;

/// `AbstractRendererFactory::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Renderer\\AbstractRendererFactory";

/// `abstract class AbstractRendererFactory`: the protected properties;
/// a bridge's factory holds one and gives its supported schemes.
#[derive(Debug, Clone)]
pub struct AbstractRendererFactory {
    /// `$this->stimulus`.
    pub stimulus: StimulusHelper,
    /// `$this->uxIconRenderer`.
    pub ux_icon_renderer: Arc<UxIconRenderer>,
}

impl AbstractRendererFactory {
    /// `parent::__construct($stimulus, $uxIconRenderer)`.
    #[must_use]
    pub const fn new(stimulus: StimulusHelper, ux_icon_renderer: Arc<UxIconRenderer>) -> Self {
        Self {
            stimulus,
            ux_icon_renderer,
        }
    }

    /// `supports($dsn)`: whether the DSN's scheme is one of
    /// `getSupportedSchemes()`.
    #[must_use]
    pub fn supports(dsn: &Dsn, supported_schemes: &[&str]) -> bool {
        supported_schemes
            .iter()
            .any(|scheme| dsn.get_scheme().as_bytes() == scheme.as_bytes())
    }

    /// `getUser($dsn)`.
    ///
    /// # Errors
    ///
    /// `IncompleteDsnException` when the DSN has no user.
    pub fn get_user(dsn: &Dsn) -> Result<PhpString, Error> {
        dsn.get_user()
            .cloned()
            .ok_or_else(|| Error::new(INCOMPLETE_DSN_EXCEPTION, "User is not set."))
    }
}
