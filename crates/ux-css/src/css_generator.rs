//! Port of `Symfony\UX\Css\CssGenerator` (internal).
//!
//! It writes the CSS of every token and of the given styles: one rule per
//! style, however many templates use it.
//!
//! Upstream: symfony/ux-css src/CssGenerator.php

#[expect(
    clippy::disallowed_types,
    reason = "the engine is shared with the validator, as PHP shares objects"
)]
use std::sync::Arc;

use indexmap::IndexSet;
use php_value::PhpArray;

use crate::engine::Engine;
use crate::engine::atomic_style::AtomicStyle;
use crate::engine::css::root::Root;
use crate::engine::style_entry::StyleEntry;
use crate::exception::Error;

/// How [`CssGenerator::generate`] writes the CSS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    /// With line breaks and indents.
    #[default]
    Readable,
    /// `compact: true`.
    Compact,
}

/// `CssGenerator`.
#[derive(Debug)]
#[expect(clippy::disallowed_types, reason = "see the import")]
pub struct CssGenerator {
    engine: Arc<Engine>,
}

impl CssGenerator {
    /// `new CssGenerator($engine)`.
    #[must_use]
    #[expect(clippy::disallowed_types, reason = "see the import")]
    pub const fn new(engine: Arc<Engine>) -> Self {
        Self { engine }
    }

    /// `generateWithClassNames()`: the stylesheet of these hashes, and the
    /// classes it has rules for.
    pub fn generate_with_class_names<'a>(
        &self,
        styles: impl IntoIterator<Item = &'a PhpArray>,
    ) -> Result<(String, Vec<String>), Error> {
        let atomic_styles = self.decode(styles)?;
        let css = self.render(&atomic_styles, Format::Readable)?;
        let classes: IndexSet<String> = atomic_styles
            .into_iter()
            .map(|style| style.html_class)
            .collect();
        Ok((css, classes.into_iter().collect()))
    }

    /// `generate()`.
    pub fn generate<'a>(
        &self,
        styles: impl IntoIterator<Item = &'a PhpArray>,
        format: Format,
    ) -> Result<String, Error> {
        self.render(&self.decode(styles)?, format)
    }

    /// `render()`.
    fn render(&self, atomic_styles: &[AtomicStyle], format: Format) -> Result<String, Error> {
        let stylesheet = self.engine.stylesheet()?;
        let preflight = self.engine.has_preflight();
        let reset = if preflight {
            self.engine.reset_css()?
        } else {
            Root::new()
        };
        let root = stylesheet.build(atomic_styles, &self.engine.token_css()?, &reset)?;
        if root.is_empty() {
            return Ok(String::new());
        }
        let layers: &[&str] = if preflight {
            &["reset", "tokens", "utilities"]
        } else {
            &["tokens", "utilities"]
        };
        Ok(match format {
            Format::Compact => {
                format!("@layer {};{}", layers.join(","), root.to_compact_string())
            }
            Format::Readable => format!("@layer {};\n\n{}\n", layers.join(", "), root.to_string()),
        })
    }

    /// The decoded `entries()`.
    fn decode<'a>(
        &self,
        styles: impl IntoIterator<Item = &'a PhpArray>,
    ) -> Result<Vec<AtomicStyle>, Error> {
        let encoder = self.engine.encoder()?;
        let mut entries: IndexSet<StyleEntry> = IndexSet::new();
        for style in styles {
            entries.extend(encoder.encode(style)?);
        }
        let entries: Vec<StyleEntry> = entries.into_iter().collect();
        self.engine.decoder()?.decode(&entries)
    }
}
