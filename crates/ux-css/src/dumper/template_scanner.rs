//! Port of `Symfony\UX\Css\Dumper\TemplateScanner` (internal): parses a
//! template, without compiling it, to collect the style hashes of its
//! `css()` and `cva()` calls.
//!
//! Upstream: symfony/ux-css src/Dumper/TemplateScanner.php

#![expect(
    clippy::disallowed_types,
    reason = "the scanner shares the twig service, as in PHP"
)]

use std::sync::{Arc, Mutex};

use php_value::PhpArray;
use symfony_twig_bridge::service::EnvironmentObject;

use crate::twig::css_node_visitor::CssNodeVisitor;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Css\\Dumper\\TemplateScanner";

/// What `scan()` gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Scanned {
    /// The file of the template, empty when it has none.
    pub path: String,
    /// The style hashes of its `css()` and `cva()` calls.
    pub styles: Vec<PhpArray>,
}

/// `TemplateScanner`.
#[derive(Debug)]
pub struct TemplateScanner {
    twig: Arc<EnvironmentObject>,
    node_visitor: CssNodeVisitor,
}

/// Stops the collection of the style hashes when it is dropped.
struct Collection<'a>(&'a CssNodeVisitor);

impl Drop for Collection<'_> {
    fn drop(&mut self) {
        self.0.collect_into(None);
    }
}

impl TemplateScanner {
    /// `new TemplateScanner($twig, $nodeVisitor)`.
    #[must_use]
    pub const fn new(twig: Arc<EnvironmentObject>, node_visitor: CssNodeVisitor) -> Self {
        Self { twig, node_visitor }
    }

    /// `scan()`: an error when the template cannot be parsed or a `css()`
    /// or `cva()` call is invalid.
    pub fn scan(&self, name: &str) -> Result<Scanned, twig::Error> {
        self.twig.with_environment(|twig| {
            let loader = twig
                .loader()
                .ok_or_else(|| twig::Error::logic("You must set a loader first."))?;
            let source = loader.source_context(name.as_bytes())?;
            let path = String::from_utf8_lossy(source.path()).into_owned();
            let has = |call: &[u8]| source.code().windows(call.len()).any(|code| code == call);
            if !has(b"css(") && !has(b"cva(") {
                return Ok(Scanned {
                    path,
                    styles: Vec::new(),
                });
            }

            let styles = Arc::new(Mutex::new(Vec::new()));
            let collected = Arc::clone(&styles);
            self.node_visitor
                .collect_into(Some(Box::new(move |hash: &PhpArray| {
                    if let Ok(mut styles) = collected.lock() {
                        styles.push(hash.clone());
                    }
                })));
            let collection = Collection(&self.node_visitor);
            twig.parse(twig.tokenize(source)?)?;
            drop(collection);

            let styles = styles.lock().map(|mut styles| styles.split_off(0));
            Ok(Scanned {
                path,
                styles: styles.unwrap_or_default(),
            })
        })
    }
}
