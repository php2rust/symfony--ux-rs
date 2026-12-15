//! `InlineExamplesConverter`: one-shot migration that turns a README's
//! `::: example <Name> {opts}` directives into inline ```` ```twig ````
//! blocks.
//!
//! Runnable examples become ```` ```twig {"preview":true, ...opts} ````;
//! the `Usage` block stays a plain ```` ```twig ```` (static signature).
//! The example code is read through the given callback.
//!
//! Upstream: symfony/ux-toolkit src/Doc/InlineExamplesConverter.php

use php_value::json::{JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE, decode_assoc, encode};
use php_value::{Key, PhpArray, Value};

use crate::regex;

/// `final class InlineExamplesConverter`.
#[derive(Debug, Clone, Copy, Default)]
pub struct InlineExamplesConverter;

impl InlineExamplesConverter {
    /// `convert($readme, $readExample)`.
    pub fn convert(readme: &str, mut read_example: impl FnMut(&str) -> String) -> String {
        regex::replace_callback(r"/^::: example (?<rest>.+)$/m", readme, |m| {
            let (name, options) = parse(m.name("rest"));
            let code = read_example(&name);
            let code = code.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']);

            if name == "Usage" {
                return format!("```twig\n{code}\n```");
            }

            let mut info = PhpArray::new();
            info.insert(Key::from("preview"), Value::Bool(true));
            for (key, value) in options.iter() {
                if !info.contains_key(key) {
                    info.insert(key.clone(), value.clone());
                }
            }
            let info = encode(
                &Value::Array(info),
                JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE,
                512,
            )
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();

            format!("```twig {info}\n{code}\n```")
        })
    }
}

fn parse(argument: &str) -> (String, PhpArray) {
    let name = argument.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']);

    if let Some(m) = regex::first(r"/^(.*?)\s*(\{.*\})$/s", name)
        && let Ok(Value::Array(decoded)) = decode_assoc(m.get(2).as_bytes(), 512, false)
    {
        return (
            m.get(1)
                .trim_end_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
                .to_owned(),
            decoded,
        );
    }

    (name.to_owned(), PhpArray::new())
}
