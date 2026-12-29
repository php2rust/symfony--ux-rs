//! Port of `Symfony\UX\Css\Twig\CssSyntaxError` (internal): a `css()` call
//! that cannot be compiled, for an invalid style or a value that the
//! engine refuses.
//!
//! It is a Twig syntax error whose previous exception is the refusal.
//!
//! Upstream: symfony/ux-css src/Twig/CssSyntaxError.php

use twig::{ErrorKind, Node};

use crate::exception::{self, Error};

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Css\\Twig\\CssSyntaxError";

/// `new CssSyntaxError($e->getMessage(), $node->getTemplateLine(), $node->getSourceContext(), $e)`.
#[must_use]
pub fn new(error: &Error, node: &Node) -> twig::Error {
    twig::Error::syntax(error.message(), node.line(), node.source_context())
        .with_previous(exception::to_twig(error))
}

/// `$e instanceof CssSyntaxError`.
#[must_use]
pub fn is(error: &twig::Error) -> bool {
    error.kind() == ErrorKind::Syntax
        && error
            .previous()
            .is_some_and(|previous| previous.kind() == ErrorKind::Exception)
}
