//! `RenderedRecipeDoc`: a recipe's documentation as HTML, with its table
//! of contents.
//!
//! Upstream: symfony/ux-toolkit src/Doc/RenderedRecipeDoc.php

/// One entry of the table of contents: `array{level: int, title: string,
/// id: string}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableOfContentsItem {
    /// `level`: 2 or 3.
    pub level: i64,
    /// `title`: the heading's inner HTML.
    pub title: String,
    /// `id`: the heading's anchor.
    pub id: String,
}

/// `final class RenderedRecipeDoc`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedRecipeDoc {
    /// `$html`.
    pub html: String,
    /// `$tableOfContents`.
    pub table_of_contents: Vec<TableOfContentsItem>,
}
