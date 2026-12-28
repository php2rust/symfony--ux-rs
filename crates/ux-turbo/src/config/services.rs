//! Port of config/services.php: the Turbo Frame, the broadcasters, the
//! Twig extension and runtime, the Doctrine listener and the request
//! listener.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo config/services.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, tagged_iterator, tagged_locator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

use crate::classes::{
    BROADCAST_LISTENER, BROADCASTER_INTERFACE, ID_ACCESSOR, IMUX_BROADCASTER, REQUEST_LISTENER,
    TWIG_BROADCASTER,
};
use crate::turbo_frame::TurboFrame;
use crate::twig::turbo_runtime::CLASS as TURBO_RUNTIME;
use crate::twig::twig_extension::CLASS as TWIG_EXTENSION;

/// `KernelEvents::REQUEST`.
const KERNEL_REQUEST: &str = "kernel.request";

/// `return static function (ContainerConfigurator $container): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(Some("turbo.frame"), Some(TurboFrame::CLASS))?
        .args(php_array![service("request_stack")])?
        .public()?;
    // The configurator sets the alias public on the container.
    let _alias = services.alias(TurboFrame::CLASS, "turbo.frame")?.public();

    services
        .set(Some("turbo.broadcaster.imux"), Some(IMUX_BROADCASTER))?
        .args(php_array![tagged_iterator(
            "turbo.broadcaster",
            None,
            PhpArray::new(),
            true
        )])?;
    services.alias(BROADCASTER_INTERFACE, "turbo.broadcaster.imux")?;

    services
        .set(Some("turbo.id_accessor"), Some(ID_ACCESSOR))?
        .args(php_array![
            service("property_accessor").null_on_invalid(),
            service("doctrine").null_on_invalid(),
        ])?;

    services
        .set(
            Some("turbo.broadcaster.action_renderer"),
            Some(TWIG_BROADCASTER),
        )?
        .args(php_array![
            service(".inner"),
            service("twig"),
            abstract_arg("entity template prefixes"),
            service("turbo.id_accessor"),
        ])?
        .decorate(
            Some("turbo.broadcaster.imux"),
            None,
            0,
            InvalidBehavior::Exception,
        )?;

    services
        .set(Some("turbo.twig.extension"), Some(TWIG_EXTENSION))?
        .tag("twig.extension", PhpArray::new())?;

    services
        .set(Some("turbo.twig.runtime"), Some(TURBO_RUNTIME))?
        .args(php_array![
            tagged_locator(
                "turbo.renderer.stream_listen",
                Some("transport"),
                PhpArray::new(),
                true
            ),
            abstract_arg("default_transport"),
            service("turbo.frame"),
            tagged_locator(
                "turbo.stream_source_renderer",
                Some("transport"),
                PhpArray::new(),
                true
            ),
        ])?
        .tag("twig.runtime", PhpArray::new())?;

    services
        .set(
            Some("turbo.doctrine.event_listener"),
            Some(BROADCAST_LISTENER),
        )?
        .args(php_array![
            service("turbo.broadcaster.imux"),
            service("annotation_reader").null_on_invalid(),
        ])?
        .tag("doctrine.event_listener", php_array!["event" => "onFlush"])?
        .tag(
            "doctrine.event_listener",
            php_array!["event" => "postFlush"],
        )?
        .tag("kernel.reset", php_array!["method" => "reset"])?;

    services
        .set(
            Some("turbo.kernel.request_listener"),
            Some(REQUEST_LISTENER),
        )?
        .tag(
            "kernel.event_listener",
            php_array!["event" => KERNEL_REQUEST, "priority" => 256],
        )?;

    Ok(())
}
