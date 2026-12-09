//! Port of `Symfony\UX\TwigComponent\Test\RenderedComponent`: the HTML
//! of a rendered component.
//!
//! symfony/dom-crawler is not ported, so `crawler()` gives the
//! `LogicException` PHP gives when that package is not installed.
//!
//! Upstream: symfony/ux-twig-component src/Test/RenderedComponent.php

use std::fmt;

use php_value::{PhpArray, PhpObject, PhpString};
use twig::Error;

/// The class.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\Test\\RenderedComponent";

/// `RenderedComponent` (a `Stringable`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedComponent {
    html: String,
}

impl RenderedComponent {
    /// `new RenderedComponent($html)` (internal).
    #[must_use]
    pub const fn new(html: String) -> Self {
        Self { html }
    }

    /// `crawler()`.
    ///
    /// # Errors
    ///
    /// The `LogicException` of a missing symfony/dom-crawler, always.
    #[expect(
        clippy::unused_self,
        reason = "PHP's instance method; the crawler needs symfony/dom-crawler"
    )]
    pub fn crawler(&self) -> Result<(), Error> {
        Err(Error::exception(
            "LogicException",
            format!(
                "\"symfony/dom-crawler\" is required to use \"{CLASS}::crawler()\" (install with \"composer require symfony/dom-crawler\")."
            ),
        ))
    }

    /// `toString()`.
    #[must_use]
    pub fn to_html(&self) -> &str {
        &self.html
    }
}

/// `__toString()`.
impl fmt::Display for RenderedComponent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.html)
    }
}

impl PhpObject for RenderedComponent {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.html.as_bytes().to_vec()))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}
