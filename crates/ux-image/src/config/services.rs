//! Port of config/services.php: the provider, its resolver, the layout
//! resolver, the renderer, the URL generator and the presets.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-image config/services.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, tagged_iterator,
};

use crate::image_presets::ImagePresets;
use crate::image_url_generator::ImageUrlGenerator;
use crate::provider::provider_interface::PROVIDER_INTERFACE;
use crate::provider::provider_resolver::ProviderResolver;
use crate::renderer::image_renderer::ImageRenderer;
use crate::renderer::image_renderer_interface::IMAGE_RENDERER_INTERFACE;
use crate::renderer::layout_resolver::LayoutResolver;

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(
            Some("ux_image.provider_resolver"),
            Some(ProviderResolver::CLASS),
        )?
        .args(php_array![tagged_iterator(
            "ux_image.provider_factory",
            None,
            PhpArray::new(),
            true,
        )])?;

    services
        .set(Some("ux_image.provider"), Some(PROVIDER_INTERFACE))?
        .factory(php_array![
            service("ux_image.provider_resolver"),
            "fromString"
        ])?
        .args(php_array![abstract_arg("provider dsn")])?;

    services
        .set(
            Some("ux_image.layout_resolver"),
            Some(LayoutResolver::CLASS),
        )?
        .args(php_array![abstract_arg("resolutions")])?;

    services
        .set(Some("ux_image.renderer"), Some(ImageRenderer::CLASS))?
        .args(php_array![
            service("ux_image.provider"),
            service("ux_image.layout_resolver"),
            abstract_arg("formats"),
            service("ux_image.url_generator"),
            service(".ux_image.presets"),
        ])?;

    services
        .set(
            Some("ux_image.url_generator"),
            Some(ImageUrlGenerator::CLASS),
        )?
        .args(php_array![service("ux_image.provider")])?
        .arg("$presets", service(".ux_image.presets"))?;

    services
        .set(Some(".ux_image.presets"), Some(ImagePresets::CLASS))?
        .args(php_array![abstract_arg("presets")])?;

    services.alias(ImageUrlGenerator::CLASS, "ux_image.url_generator")?;
    services.alias(IMAGE_RENDERER_INTERFACE, "ux_image.renderer")?;

    Ok(())
}
