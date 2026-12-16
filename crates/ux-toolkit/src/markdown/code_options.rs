//! `CodeOptions`: the typed options a fenced code block declares in its
//! `{json}` info string.
//!
//! Upstream: symfony/ux-toolkit src/Markdown/CodeOptions.php

use php_value::json::{JSON_UNESCAPED_SLASHES, decode_assoc, encode};
use php_value::{Key, PhpArray, Value};

/// `final class CodeOptions`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodeOptions {
    /// `$filename`: the file name shown above the block.
    pub filename: Option<String>,
    /// `$collapseClass`: whether long `class` attributes collapse.
    pub collapse_class: bool,
}

impl CodeOptions {
    /// `new CodeOptions($filename, $collapseClass)`.
    pub const fn new(filename: Option<String>, collapse_class: bool) -> Self {
        Self {
            filename,
            collapse_class,
        }
    }

    /// `fromInfoJson($json)`: the options of a fenced block's `{json}`
    /// info string, or `None` when it carries no JSON (or malformed JSON).
    pub fn from_info_json(json: &str) -> Option<Self> {
        match decode_assoc(json.as_bytes(), 512, false) {
            Ok(Value::Array(options)) => Some(Self::from_decoded(&options)),
            _ => None,
        }
    }

    /// `fromDecoded($options)`: the options of an already-decoded info
    /// string.
    pub fn from_decoded(options: &PhpArray) -> Self {
        let filename = match options.get(&Key::from("filename")) {
            Some(Value::String(filename)) => Some(filename.to_string_lossy().into_owned()),
            _ => None,
        };
        let collapse_class = options
            .get(&Key::from("collapseClass"))
            .is_some_and(Value::is_truthy);
        Self::new(filename, collapse_class)
    }

    /// `toInfoJson()`: the options as a fenced info-string JSON fragment,
    /// or `None` when there is nothing to carry.
    pub fn to_info_json(&self) -> Option<String> {
        let mut data = PhpArray::new();
        if let Some(filename) = &self.filename {
            data.insert(Key::from("filename"), Value::from(filename.as_str()));
        }
        if self.collapse_class {
            data.insert(Key::from("collapseClass"), Value::Bool(true));
        }
        if data.is_empty() {
            return None;
        }
        encode(&Value::Array(data), JSON_UNESCAPED_SLASHES, 512)
            .ok()
            .and_then(|encoded| encoded.json)
    }
}
