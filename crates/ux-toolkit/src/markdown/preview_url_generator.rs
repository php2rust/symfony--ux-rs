//! `PreviewUrlGenerator`: the URL of a live preview of a code block.
//!
//! Upstream: symfony/ux-toolkit src/Markdown/PreviewUrlGenerator.php

use super::CodeOptions;

/// `interface PreviewUrlGenerator`.
pub trait PreviewUrlGenerator {
    /// `generate($code, $options)`: the URL to embed as a live preview of
    /// `code`, or `None` to fall back to a static block.
    fn generate(&self, code: &str, options: &CodeOptions) -> Option<String>;
}
