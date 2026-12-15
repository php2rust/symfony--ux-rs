//! `Picture` (internal): backs the `<twig:ux:picture>` component.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-image src/Twig/Components/Picture.php

use php_value::Value;
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use twig::Error;

use super::image_props::{ImageProps, Kind};
use crate::renderer::image_renderer_interface::SharedImageRenderer;
use crate::twig::image_markup;
use crate::twig::image_runtime::twig_error;

/// `final class Picture { use ImageProps; }`.
#[derive(Debug)]
pub struct Picture;

impl Picture {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Twig\\Components\\Picture";

    /// `new Picture($renderer)`, as the PHP object twig-component mounts.
    #[must_use]
    pub fn value(renderer: SharedImageRenderer) -> Value {
        ImageProps::value(Kind::Picture, renderer)
    }

    /// `html($attributes)`: the `<picture>` of the component's props.
    ///
    /// # Errors
    ///
    /// The errors of the props, of the renderer and of the markup.
    pub fn html(props: &ImageProps, attributes: &ComponentAttributes) -> Result<String, Error> {
        let (src, alt) = props.src_alt()?;
        let rendered = props
            .renderer()
            .render_picture(&src, &alt, &props.render_options()?)
            .map_err(|e| twig_error(&e))?;
        image_markup::picture(&rendered, attributes)
    }
}
