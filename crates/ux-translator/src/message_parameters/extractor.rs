//! The `Symfony\UX\Translator\MessageParameters\Extractor` namespace, and
//! its `ExtractorInterface`.
//!
//! Upstream: symfony/ux-translator src/MessageParameters/Extractor/ExtractorInterface.php

pub mod intl_message_parameters_extractor;
pub mod message_parameters_extractor;

use crate::error::Error;
use crate::message_parameters::Parameters;

/// `ExtractorInterface`.
pub trait ExtractorInterface {
    /// `extract($message)`: the parameters of the message.
    ///
    /// # Errors
    ///
    /// What the extractor throws for a message it cannot read.
    fn extract(&self, message: &[u8]) -> Result<Parameters, Error>;
}
