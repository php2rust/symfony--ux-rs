//! Port of `Symfony\UX\TwigComponent\Attribute\ExposeInTemplate`: a
//! property or method of a component that the template sees.
//!
//! Upstream: symfony/ux-twig-component src/Attribute/ExposeInTemplate.php

/// `#[ExposeInTemplate($name, $getter, $destruct)]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExposeInTemplate {
    /// The variable name to expose; `None` for the property name.
    pub name: Option<String>,
    /// The getter method to use; `None` for the property accessor.
    pub getter: Option<String>,
    /// The content is an array of variables.
    pub destruct: bool,
}

impl ExposeInTemplate {
    /// `#[ExposeInTemplate]`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `#[ExposeInTemplate(name: $name)]`.
    #[must_use]
    pub fn named(name: &str) -> Self {
        Self {
            name: Some(name.to_owned()),
            ..Self::default()
        }
    }

    /// `#[ExposeInTemplate(destruct: true)]`.
    #[must_use]
    pub fn destruct() -> Self {
        Self {
            destruct: true,
            ..Self::default()
        }
    }

    /// With `getter: $getter`.
    #[must_use]
    pub fn with_getter(mut self, getter: &str) -> Self {
        self.getter = Some(getter.to_owned());
        self
    }
}
