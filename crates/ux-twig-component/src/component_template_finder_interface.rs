//! Port of `Symfony\UX\TwigComponent\ComponentTemplateFinderInterface`.
//!
//! Upstream: symfony/ux-twig-component src/ComponentTemplateFinderInterface.php

/// `ComponentTemplateFinderInterface`.
pub trait ComponentTemplateFinderInterface {
    /// `findAnonymousComponentTemplate($name)`: the template of an
    /// anonymous component, `None` when there is none.
    fn find_anonymous_component_template(&self, name: &[u8]) -> Option<Vec<u8>>;
}
