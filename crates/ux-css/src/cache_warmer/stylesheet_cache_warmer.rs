//! Port of `Symfony\UX\Css\CacheWarmer\StylesheetCacheWarmer` (internal):
//! writes the stylesheet of every template when the cache is built.
//!
//! It is not optional, so that a container built on the first request of a
//! production server writes it too.
//!
//! Upstream: symfony/ux-css src/CacheWarmer/StylesheetCacheWarmer.php

#![expect(
    clippy::disallowed_types,
    reason = "the warmer shares the dumper, as in PHP"
)]

use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Thrown, Value};

use crate::dumper::stylesheet_dumper::StylesheetDumper;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Css\\CacheWarmer\\StylesheetCacheWarmer";

const INTERFACES: [&str; 2] = [
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface",
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface",
];

/// `StylesheetCacheWarmer`.
#[derive(Debug)]
pub struct StylesheetCacheWarmer {
    dumper: Arc<StylesheetDumper>,
}

impl StylesheetCacheWarmer {
    /// `new StylesheetCacheWarmer($dumper)`.
    #[must_use]
    pub const fn new(dumper: Arc<StylesheetDumper>) -> Self {
        Self { dumper }
    }

    /// `isOptional()`.
    #[must_use]
    #[expect(clippy::unused_self, reason = "the method of CacheWarmerInterface")]
    pub const fn is_optional(&self) -> bool {
        false
    }

    /// `warmUp()`: no class to preload.
    pub fn warm_up(&self) -> Result<(), Thrown> {
        self.dumper.dump()
    }
}

impl PhpObject for StylesheetCacheWarmer {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS)
            || INTERFACES.iter().any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["isOptional", "warmUp"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "isoptional" => Some(Ok(Value::Bool(self.is_optional()))),
            "warmup" => Some(self.warm_up().map(|()| Value::Array(PhpArray::new()))),
            _ => None,
        }
    }
}
