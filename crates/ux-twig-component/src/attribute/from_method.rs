//! Port of `Symfony\UX\TwigComponent\Attribute\FromMethod`: a template
//! that a method of the component gives.
//!
//! Upstream: symfony/ux-twig-component src/Attribute/FromMethod.php

/// `FromMethod`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FromMethod {
    /// `$method`.
    pub method: String,
}

impl FromMethod {
    /// `new FromMethod($method)`.
    #[must_use]
    pub fn new(method: &str) -> Self {
        Self {
            method: method.to_owned(),
        }
    }
}
