//! Port of `Symfony\UX\TwigComponent\Twig\TwigEnvironmentConfigurator`
//! (internal): marks `ComponentAttributes` as safe for the `html`
//! escaping strategy.
//!
//! PHP decorates the `EnvironmentConfigurator` of symfony/twig-bundle, which is
//! not ported, so [`configure`] is the part this package adds.
//!
//! Upstream: symfony/ux-twig-component src/Twig/TwigEnvironmentConfigurator.php

use twig::Environment;

use crate::component_attributes;
use crate::twig::interpreted;

/// `configure($environment)`, after the decorated configurator.
///
/// It also lets templates that are read at run time use components.
pub fn configure(environment: &Environment) {
    interpreted::register();
    environment
        .escaper_mut()
        .add_safe_class(component_attributes::CLASS, &[b"html"]);
}
