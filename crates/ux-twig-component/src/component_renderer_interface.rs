//! Port of `Symfony\UX\TwigComponent\ComponentRendererInterface`.
//!
//! Upstream: symfony/ux-twig-component src/ComponentRendererInterface.php

use php_value::PhpArray;
use twig::{Environment, Error};

/// `ComponentRendererInterface`. The Twig environment that renders is
/// given with each call: twig-rs environments are not shared between
/// threads, so the renderer does not keep one.
pub trait ComponentRendererInterface {
    /// `createAndRender($name, $props)`: creates and renders a Twig
    /// component.
    ///
    /// # Errors
    ///
    /// What creating or rendering the component throws.
    fn create_and_render(
        &self,
        env: &Environment,
        name: &[u8],
        props: PhpArray,
    ) -> Result<Vec<u8>, Error>;
}
