//! How the Markdown renderers render their Twig templates and report a
//! Twig error to league/commonmark.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the renderers share the Twig environment (Rc), as PHP shares the object"
)]

use std::fmt;
use std::rc::Rc;

use league_commonmark::exception::{Error, Result};
use league_commonmark::node::Node;
use php_value::PhpArray;

/// The Twig error classes, as `'static` class names for
/// [`Error::Php`].
const TWIG_ERRORS: [&str; 4] = [
    "Twig\\Error\\LoaderError",
    "Twig\\Error\\RuntimeError",
    "Twig\\Error\\SyntaxError",
    "Twig\\Error\\Error",
];

/// `$twig->render($name, $context)`.
pub(super) fn render(twig: &SharedTwig, name: &str, context: PhpArray) -> Result<String> {
    twig.0
        .render(name.as_bytes(), context)
        .map(|out| String::from_utf8_lossy(&out).into_owned())
        .map_err(|error| {
            let class = TWIG_ERRORS
                .into_iter()
                .find(|class| *class == error.class())
                .unwrap_or("Twig\\Error\\Error");
            Error::Php {
                class,
                message: String::from_utf8_lossy(error.message()).into_owned(),
            }
        })
}

/// `new \InvalidArgumentException(sprintf('Expected instance of "%s",
/// got "%s"', $expected, $node::class))`.
pub(super) fn unexpected_node(expected: &str, node: &Node) -> Error {
    Error::Php {
        class: "InvalidArgumentException",
        message: format!(
            "Expected instance of \"{expected}\", got \"{}\"",
            node.class()
        ),
    }
}

/// The Twig environment a renderer shares (`\Twig\Environment`).
#[derive(Clone)]
pub(super) struct SharedTwig(pub(super) Rc<::twig::Environment>);

impl fmt::Debug for SharedTwig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Twig\\Environment")
    }
}
