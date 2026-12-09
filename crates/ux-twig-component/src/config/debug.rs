//! Port of config/debug.php: the component logger listener and the data
//! collector of the profiler.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-twig-component config/debug.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};

use crate::event_listener::twig_component_logger_listener;

/// `TwigComponentDataCollector::class`.
const DATA_COLLECTOR: &str =
    "Symfony\\UX\\TwigComponent\\DataCollector\\TwigComponentDataCollector";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(
            Some("ux.twig_component.component_logger_listener"),
            Some(twig_component_logger_listener::CLASS),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;

    services
        .set(
            Some("ux.twig_component.data_collector"),
            Some(DATA_COLLECTOR),
        )?
        .args(php_array![
            service("ux.twig_component.component_logger_listener"),
            service("twig"),
            abstract_arg("profiler collect components"),
        ])?
        .tag(
            "data_collector",
            php_array![
                "template" => "@TwigComponent/Collector/twig_component.html.twig",
                "id" => "twig_component",
                "priority" => 256,
            ],
        )?;

    Ok(())
}
