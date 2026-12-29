//! Port of `Symfony\UX\Css\Engine\TransformArgs` (internal): what a utility
//! transform receives besides the value, like Panda's `TransformArgs`.
//!
//! Upstream: symfony/ux-css src/Engine/TransformArgs.php

use php_value::Value;

use crate::engine::js_value;
use crate::engine::tokens::{ColorMix, Tokens};
use crate::exception::Error;

/// `TransformArgs`.
#[derive(Debug, Clone, Copy)]
pub struct TransformArgs<'a> {
    /// `$raw`: the value before it was resolved against the utility values.
    pub raw: &'a Value,
    tokens: &'a Tokens,
}

impl<'a> TransformArgs<'a> {
    /// `new TransformArgs($raw, $tokens)`.
    #[must_use]
    pub const fn new(raw: &'a Value, tokens: &'a Tokens) -> Self {
        Self { raw, tokens }
    }

    /// `token()`.
    #[must_use]
    pub fn token(&self, path: &str) -> Option<&'a str> {
        self.tokens.get_var(path)
    }

    /// `hasToken()`.
    #[must_use]
    pub fn has_token(&self, path: &str) -> bool {
        self.tokens.has(path)
    }

    /// `colorMix()`; `None` is upstream's `invalid`.
    pub fn color_mix(&self, value: &Value) -> Result<Option<ColorMix>, Error> {
        match value {
            Value::String(value) if !value.as_bytes().is_empty() => Ok(self
                .tokens
                .color_mix(js_value::text(value.as_bytes())?)?
                .ok()),
            _ => Ok(None),
        }
    }
}
