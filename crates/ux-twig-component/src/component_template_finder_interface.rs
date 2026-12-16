//! Port of `Symfony\UX\TwigComponent\ComponentTemplateFinderInterface`.
//!
//! Upstream: symfony/ux-twig-component src/ComponentTemplateFinderInterface.php

use twig::Error;

/// `ComponentTemplateFinderInterface`.
pub trait ComponentTemplateFinderInterface {
    /// `findAnonymousComponentTemplate($name)`: the template of an
    /// anonymous component, `None` when there is none.
    ///
    /// # Errors
    ///
    /// What an implementation throws.
    fn find_anonymous_component_template(&self, name: &[u8]) -> Result<Option<Vec<u8>>, Error>;

    /// `$this instanceof $class`, for a class other than this interface
    /// (`false`: an implementation that does not tell).
    fn instance_of(&self, class: &str) -> bool {
        let _ = class;
        false
    }
}
