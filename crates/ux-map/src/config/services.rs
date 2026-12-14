//! Port of config/services.php: the renderers, the renderer factories
//! and the Twig extension and runtime.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map config/services.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, tagged_iterator,
};

use crate::icon::ux_icon_renderer::CLASS as UX_ICON_RENDERER;
use crate::renderer::abstract_renderer_factory::CLASS as ABSTRACT_RENDERER_FACTORY;
use crate::renderer::renderer::CLASS as RENDERER;
use crate::renderer::renderers::CLASS as RENDERERS;
use crate::twig::map_extension::CLASS as MAP_EXTENSION;
use crate::twig::map_runtime::CLASS as MAP_RUNTIME;

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(Some("ux_map.renderers"), Some(RENDERERS))?
        .factory(php_array![
            service("ux_map.renderer_factory"),
            "fromStrings"
        ])?
        .args(php_array![abstract_arg("renderers configuration")])?;

    services
        .set(Some(".ux_map.ux_icons.renderer"), Some(UX_ICON_RENDERER))?
        .args(php_array![
            service(".ux_icons.icon_renderer").null_on_invalid()
        ])?;

    services
        .set(
            Some("ux_map.renderer_factory.abstract"),
            Some(ABSTRACT_RENDERER_FACTORY),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("stimulus.helper"),
            service(".ux_map.ux_icons.renderer"),
        ])?;

    services
        .set(Some("ux_map.renderer_factory"), Some(RENDERER))?
        .args(php_array![tagged_iterator(
            "ux_map.renderer_factory",
            None,
            PhpArray::new(),
            true,
        )])?;

    services
        .set(Some("ux_map.twig_extension"), Some(MAP_EXTENSION))?
        .tag("twig.extension", PhpArray::new())?;

    services
        .set(Some("ux_map.twig_runtime"), Some(MAP_RUNTIME))?
        .args(php_array![service("ux_map.renderers")])?
        .tag("twig.runtime", PhpArray::new())?
        .tag(
            "ux.twig_component.twig_renderer",
            php_array!["key" => "ux:map"],
        )?;

    Ok(())
}
