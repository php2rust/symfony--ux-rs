//! Port of `Symfony\UX\Translator\MessageParameters\Extractor\IntlMessageParametersExtractor`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/MessageParameters/Extractor/IntlMessageParametersExtractor.php

use std::collections::VecDeque;

use php_value::Key;

use crate::error::Error;
use crate::intl::intl_message_parser::{Element, IntlMessageParser};
use crate::message_parameters::extractor::ExtractorInterface;
use crate::message_parameters::{Parameter, Parameters};

/// `IntlMessageParametersExtractor::class`.
pub const CLASS: &str =
    "Symfony\\UX\\Translator\\MessageParameters\\Extractor\\IntlMessageParametersExtractor";

/// `final class IntlMessageParametersExtractor`: the parameters of an
/// ICU message (the `+intl-icu` domains).
///
/// Upstream keeps the parameters of
/// each message, so that it parses a message of two locales once; the
/// result is the same without that.
#[derive(Debug, Clone, Copy, Default)]
pub struct IntlMessageParametersExtractor;

impl ExtractorInterface for IntlMessageParametersExtractor {
    fn extract(&self, message: &[u8]) -> Result<Parameters, Error> {
        let mut parameters = Parameters::new();
        // Early return if there is no parameter-like pattern in the message
        if !message.contains(&b'{') {
            return Ok(parameters);
        }

        let Ok(nodes) = IntlMessageParser::new(message).parse()? else {
            return Err(Error::new(
                "InvalidArgumentException",
                format!(
                    "The message \"{}\" is not a valid Intl message.",
                    String::from_utf8_lossy(message)
                ),
            ));
        };

        let name = |value: &str| Key::from_bytes(value.as_bytes());
        let mut nodes = VecDeque::from(nodes);
        while let Some(node) = nodes.pop_front() {
            match node {
                Element::Literal { .. } | Element::Pound { .. } => {}
                Element::Argument { value, .. } => {
                    // the same argument can have a format somewhere else, like in "{count, plural, other {{count} items}}"
                    parameters.set_default(name(&value), Parameter::String { values: None });
                }
                Element::Number { value, .. } => parameters.set(name(&value), Parameter::Number),
                Element::Date { value, .. } | Element::Time { value, .. } => {
                    parameters.set(name(&value), Parameter::Date);
                }
                Element::Select { value, options, .. } => {
                    // array_keys($node['options']): a numeric key is an int.
                    let values = options
                        .iter()
                        .map(|(key, _)| Key::from_bytes(key.as_bytes()))
                        .collect();
                    parameters.set(
                        name(&value),
                        Parameter::String {
                            values: Some(values),
                        },
                    );
                    nodes.extend(options.into_iter().flat_map(|(_, option)| option.value));
                }
                Element::Plural { value, options, .. } => {
                    parameters.set(name(&value), Parameter::Number);
                    nodes.extend(options.into_iter().flat_map(|(_, option)| option.value));
                }
            }
        }

        Ok(parameters)
    }
}
