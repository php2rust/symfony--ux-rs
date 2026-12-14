//! Port of `Symfony\UX\Translator\MessageParameters\Printer\TypeScriptMessageParametersPrinter`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/MessageParameters/Printer/TypeScriptMessageParametersPrinter.php

use std::fmt::Write as _;

use crate::message_parameters::{Parameter, Parameters};

/// `TypeScriptMessageParametersPrinter::class`.
pub const CLASS: &str =
    "Symfony\\UX\\Translator\\MessageParameters\\Printer\\TypeScriptMessageParametersPrinter";

/// `final class TypeScriptMessageParametersPrinter`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TypeScriptMessageParametersPrinter;

impl TypeScriptMessageParametersPrinter {
    /// `print($parameters)`: the TypeScript type of the parameters. (The
    /// `Unknown type` exception of upstream cannot happen: a
    /// [`Parameter`] has one of the three types.)
    #[must_use]
    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "upstream's print() is an instance method"
    )]
    pub fn print(&self, parameters: &Parameters) -> String {
        if parameters.is_empty() {
            return "NoParametersType".to_owned();
        }

        let mut r#type = "{ ".to_owned();
        for (name, parameter) in parameters.iter() {
            let value = match parameter {
                Parameter::Number => "number".to_owned(),
                Parameter::String {
                    values: Some(values),
                } => values
                    .iter()
                    .map(|value| {
                        // `static fn (string $val)` without strict types:
                        // an int key is its string.
                        let value = value.bytes();
                        if *value == *b"other" {
                            "string".to_owned()
                        } else {
                            format!("'{}'", String::from_utf8_lossy(&value))
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("|"),
                Parameter::String { values: None } => "string".to_owned(),
                Parameter::Date => "Date".to_owned(),
            };

            let _ = write!(
                r#type,
                "'{}': {value}, ",
                String::from_utf8_lossy(&name.bytes())
            );
        }

        let mut r#type = r#type.trim_end_matches([',', ' ']).to_owned();
        r#type.push_str(" }");

        r#type
    }
}
