//! Port of `Symfony\UX\Css\Engine\GroupedStyles` (internal): Panda's
//! `serializeStyles()` (packages/core/src/serialize.ts), style objects
//! keyed by selector, not by class.
//!
//! Values go through the same utilities and tokens as the atomic styles,
//! and each selector keeps its own rule.
//!
//! Upstream: symfony/ux-css src/Engine/GroupedStyles.php

use std::collections::HashSet;
use std::sync::LazyLock;

use php_value::{PhpArray, Value};

use crate::engine::conditions::Conditions;
use crate::engine::css::Root;
use crate::engine::style_decoder::StyleDecoder;
use crate::engine::style_encoder::StyleEncoder;
use crate::engine::utilities::Utilities;
use crate::engine::{js_value, selectors, style_stringifier};
use crate::exception::Error;
use crate::{php, resources};

/// `$properties`: the CSS properties.
static PROPERTIES: LazyLock<HashSet<String>> = LazyLock::new(|| {
    php::texts(resources::CSS_TYPES.get(&"properties".into()))
        .unwrap_or_default()
        .into_iter()
        .collect()
});

/// `GroupedStyles`.
#[derive(Debug, Clone, Copy)]
pub struct GroupedStyles<'a> {
    utilities: &'a Utilities,
    conditions: &'a Conditions,
    encoder: StyleEncoder<'a>,
    decoder: StyleDecoder<'a>,
}

impl<'a> GroupedStyles<'a> {
    /// `new GroupedStyles($utilities, $conditions, $encoder, $decoder)`.
    #[must_use]
    pub const fn new(
        utilities: &'a Utilities,
        conditions: &'a Conditions,
        encoder: StyleEncoder<'a>,
        decoder: StyleDecoder<'a>,
    ) -> Self {
        Self {
            utilities,
            conditions,
            encoder,
            decoder,
        }
    }

    /// `serialize()`: style objects by selector; a nested object whose key
    /// is neither a property nor a condition is a selector.
    pub fn serialize(&self, styles: &PhpArray) -> Result<Root, Error> {
        let mut result = PhpArray::new();
        for (scope, style) in styles {
            let style = style
                .as_array()
                .ok_or_else(|| Error::type_error("The styles of a selector must be an array."))?;
            let entries = self.encoder.encode(&self.rewrite_selectors(style)?)?;
            result.insert(scope.clone(), Value::Array(self.decoder.group(&entries)?));
        }
        style_stringifier::stringify(&result)
    }

    /// `rewriteSelectors()`: rewrites a selector like "body, :root" to
    /// "& body, & :root", so that it is parsed as a nested selector.
    fn rewrite_selectors(&self, style: &PhpArray) -> Result<PhpArray, Error> {
        let mut rewritten = PhpArray::new();
        for (key, value) in style {
            let Value::Array(nested) = value else {
                rewritten.insert(key.clone(), value.clone());
                continue;
            };
            let key = js_value::key_text(key)?;
            let nested = Value::Array(self.rewrite_selectors(nested)?);
            if self.conditions.is_condition(&key)
                || self.utilities.get(&key).is_some()
                || PROPERTIES.contains(&*key)
            {
                rewritten.insert(&*key, nested);
            } else {
                let selectors: Vec<String> = selectors::parse(&key)
                    .iter()
                    .map(|selector| format!("& {selector}"))
                    .collect();
                rewritten.insert(selectors.join(", "), nested);
            }
        }
        Ok(rewritten)
    }
}
