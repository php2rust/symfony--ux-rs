//! Port of `Symfony\UX\LiveComponent\Util\ModelBindingParser` (internal):
//! parses the "data-model" format.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Util/ModelBindingParser.php

use php_value::Thrown;

/// `array{child: string, parent: string}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    /// `child`.
    pub child: String,
    /// `parent`.
    pub parent: String,
}

/// `class ModelBindingParser`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ModelBindingParser;

impl ModelBindingParser {
    /// `parse($modelString)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for a binding with more than one colon.
    #[expect(clippy::unused_self, reason = "upstream's instance method")]
    pub fn parse(self, model_string: &str) -> Result<Vec<Binding>, Thrown> {
        let binding_strings = php_trim(model_string).split(' ');

        let mut bindings = Vec::new();
        for binding_string in binding_strings {
            let binding_string = php_trim(binding_string);
            // if ($bindingString): "" and "0" are falsy
            if !binding_string.is_empty() && binding_string != "0" {
                bindings.push(Self::parse_binding(binding_string)?);
            }
        }

        Ok(bindings)
    }

    /// `parseBinding($bindingString)`.
    fn parse_binding(binding_string: &str) -> Result<Binding, Thrown> {
        let parts: Vec<&str> = binding_string.split(':').collect();

        match parts.as_slice() {
            [parent] => Ok(Binding {
                child: "value".to_owned(),
                parent: (*parent).to_owned(),
            }),
            [parent, child] => Ok(Binding {
                child: (*child).to_owned(),
                parent: (*parent).to_owned(),
            }),
            _ => Err(Thrown::new(
                "InvalidArgumentException",
                format!(
                    "Invalid value \"{binding_string}\" given for \"data-model\". Format should be \"childValue:parentValue\" or just \"parentValue\" to use \"value\" for the child."
                ),
                0,
            )),
        }
    }
}

/// `trim($s)`, with PHP's default characters.
fn php_trim(s: &str) -> &str {
    s.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}
