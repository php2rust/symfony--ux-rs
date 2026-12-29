//! Port of `Symfony\UX\Css\Tests\Golden\PandaCase`.
//!
//! Upstream: symfony/ux-css tests/Golden/PandaCase.php

use php_value::{PhpArray, Value};

use crate::{at, text};

/// `PandaCase`.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "the flags of upstream")]
pub struct PandaCase {
    pub id: String,
    pub kind: String,
    pub config: String,
    pub inputs: PhpArray,
    pub expected: PhpArray,
    pub user_config: PhpArray,
    pub config_patch: Option<PhpArray>,
    pub unsupported: Option<String>,
    pub expect_type_error: bool,
    pub undefined_values: bool,
    source: String,
}

impl PandaCase {
    /// `fromArray()`.
    pub fn from_array(data: &PhpArray) -> Self {
        let string = |key: &str| {
            data.get(&key.into())
                .filter(|value| !value.is_null())
                .map(|value| text(value).to_owned())
        };
        let flag = |key: &str| data.get(&key.into()).is_some_and(Value::is_truthy);
        let source = at(data, &["source"]);
        let line = match source.get(&"line".into()) {
            Some(Value::Int(line)) => line.to_string(),
            _ => "?".to_owned(),
        };
        Self {
            id: string("id").unwrap(),
            kind: string("kind").unwrap(),
            config: string("config").unwrap(),
            inputs: at(data, &["inputs"]),
            expected: at(data, &["expected"]),
            user_config: at(data, &["userConfig"]),
            config_patch: data
                .get(&"configPatch".into())
                .and_then(Value::as_array)
                .cloned(),
            unsupported: string("unsupported"),
            expect_type_error: flag("expectTypeError"),
            undefined_values: flag("undefinedValues"),
            source: format!("{}:{line}", text(source.get(&"file".into()).unwrap())),
        }
    }

    /// `matches()`.
    pub fn matches(&self, actual: &str) -> bool {
        self.normalize(actual) == self.normalize(self.expected_output())
    }

    /// `normalize()`: Panda re-parses the token CSS it writes several
    /// times, which leaves random indentation and no last semicolon before
    /// some closing braces.
    pub fn normalize(&self, css: &str) -> String {
        if self.kind != "token-css" {
            return css.to_owned();
        }
        let mut normalized = String::new();
        for (index, part) in css.split('}').enumerate() {
            if index > 0 {
                let kept = normalized.trim_end().len();
                normalized.truncate(kept);
                if normalized.ends_with(';') {
                    normalized.pop();
                }
                normalized.push('}');
            }
            normalized.push_str(part);
        }
        normalized
    }

    /// `expectedOutput()`.
    pub fn expected_output(&self) -> &str {
        let key = match self.kind.as_str() {
            "codegen-css" | "codegen-cva" => "className",
            _ => "css",
        };
        text(self.expected.get(&key.into()).unwrap())
    }

    /// `sourceLocation()`.
    pub fn source_location(&self) -> &str {
        &self.source
    }
}
