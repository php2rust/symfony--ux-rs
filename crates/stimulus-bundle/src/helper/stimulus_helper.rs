//! Port of `Symfony\UX\StimulusBundle\Helper\StimulusHelper`: makes the
//! [`StimulusAttributes`] that connect elements to Stimulus controllers.
//!
//! Upstream: symfony/stimulus-bundle src/Helper/StimulusHelper.php

use twig::Environment;
use twig::runtime::escaper::EscaperRuntime;

use crate::dto::stimulus_attributes::StimulusAttributes;

/// The charset of `new Environment(new ArrayLoader())`.
const DEFAULT_CHARSET: &[u8] = b"UTF-8";

/// `StimulusHelper`.
///
/// Twig is needed just for its escaping mechanism, so the helper keeps
/// the environment's `EscaperRuntime`.
#[derive(Debug, Clone)]
pub struct StimulusHelper {
    escaper: EscaperRuntime,
}

impl StimulusHelper {
    /// `new StimulusHelper($twig)` with the escaper of an environment of
    /// `charset` (a container's `twig` service, which the helper does not
    /// hold: it is bound to the thread that renders).
    #[must_use]
    pub fn with_charset(charset: &[u8]) -> Self {
        Self {
            escaper: EscaperRuntime::new(charset),
        }
    }

    /// `new StimulusHelper($twig)`: without an environment, the helper
    /// escapes as `new Environment(new ArrayLoader())` does.
    #[must_use]
    pub fn new(twig: Option<&Environment>) -> Self {
        Self {
            escaper: twig.map_or_else(
                || EscaperRuntime::new(DEFAULT_CHARSET),
                |env| env.escaper().clone(),
            ),
        }
    }

    /// `createStimulusAttributes()`.
    #[must_use]
    pub fn create_stimulus_attributes(&self) -> StimulusAttributes {
        StimulusAttributes::with_escaper(self.escaper.clone())
    }
}
