//! Port of `Symfony\UX\TwigComponent\Test\RenderedComponent`: the HTML
//! of a rendered component, and a `Crawler` over it.
//!
//! Upstream: symfony/ux-twig-component src/Test/RenderedComponent.php

use std::fmt;

use php_value::{PhpArray, PhpObject, PhpString};
use symfony_dom_crawler::{Crawler, CrawlerInput, Error as CrawlerError};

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

    /// `crawler()`: `new Crawler($this->html)`.
    ///
    /// # Errors
    ///
    /// The crawler's, for HTML it cannot add.
    pub fn crawler(&self) -> Result<Crawler, CrawlerError> {
        Crawler::new(Some(CrawlerInput::from(self.html.as_str())), None, None)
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
