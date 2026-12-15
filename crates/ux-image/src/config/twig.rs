//! Port of config/twig.php: the Twig extension and its runtime.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-image config/twig.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

use crate::twig::image_extension::ImageExtension;
use crate::twig::image_runtime::ImageRuntime;

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(Some("ux_image.twig_extension"), Some(ImageExtension::CLASS))?
        .tag("twig.extension", PhpArray::new())?;

    services
        .set(Some("ux_image.twig_runtime"), Some(ImageRuntime::CLASS))?
        .args(php_array![
            service("ux_image.renderer"),
            service("ux_image.url_generator"),
            service("twig"),
        ])?
        .tag("twig.runtime", PhpArray::new())?;

    Ok(())
}
