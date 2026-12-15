//! Port of `config/twig_component.php`: the `ux:image` and `ux:picture`
//! Twig components.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-image config/twig_component.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names the PHP file as scripts/sources.sh reads it"
)]

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

use crate::twig::components::image::Image;
use crate::twig::components::picture::Picture;

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(Some(".ux_image.twig_component.image"), Some(Image::CLASS))?
        .args(php_array![service("ux_image.renderer")])?
        .tag(
            "twig.component",
            php_array![
                "key" => "ux:image",
                "template" => "@UXImage/components/Image.html.twig",
            ],
        )?;

    services
        .set(
            Some(".ux_image.twig_component.picture"),
            Some(Picture::CLASS),
        )?
        .args(php_array![service("ux_image.renderer")])?
        .tag(
            "twig.component",
            php_array![
                "key" => "ux:picture",
                "template" => "@UXImage/components/Picture.html.twig",
            ],
        )?;

    Ok(())
}
