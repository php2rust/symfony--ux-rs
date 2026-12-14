//! Port of `Symfony\UX\Translator\MessageParameters\Extractor\MessageParametersExtractor`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/MessageParameters/Extractor/MessageParametersExtractor.php

use std::sync::LazyLock;

use php_pcre::Pcre;
use php_value::Key;

use crate::error::Error;
use crate::message_parameters::extractor::ExtractorInterface;
use crate::message_parameters::{Parameter, Parameters};

/// `RE_PARAMETER`: `%name%` and `{{ name }}`.
#[expect(clippy::expect_used, reason = "the pattern is a constant, valid regex")]
static RE_PARAMETER: LazyLock<Pcre> =
    LazyLock::new(|| Pcre::new(br"/(%\w+%)|({{ \w+ }})/").expect("a valid pattern"));

/// `MessageParametersExtractor::class`.
pub const CLASS: &str =
    "Symfony\\UX\\Translator\\MessageParameters\\Extractor\\MessageParametersExtractor";

/// `final class MessageParametersExtractor`: the `%name%` and
/// `{{ name }}` parameters of a message.
#[derive(Debug, Clone, Copy, Default)]
pub struct MessageParametersExtractor;

impl ExtractorInterface for MessageParametersExtractor {
    fn extract(&self, message: &[u8]) -> Result<Parameters, Error> {
        let mut parameters = Parameters::new();
        let mut offset = 0;
        // preg_match_all() fails (false) only on a match error: then no
        // parameters, as upstream.
        while let Ok(Some(groups)) = RE_PARAMETER.captures_from(message, offset) {
            let Some((start, end)) = groups[0] else {
                break;
            };
            let found = &message[start..end];
            let parameter = if found == b"%count%" {
                Parameter::Number
            } else {
                Parameter::String { values: None }
            };
            parameters.set(Key::from_bytes(found), parameter);
            offset = end;
        }

        Ok(parameters)
    }
}
