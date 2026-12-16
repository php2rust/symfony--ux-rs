//! The bundle's services as PHP objects, and their constructors.
//!
//! A container made by symfony-rs's `ContainerBuilder` holds PHP values.
//! [`register_classes`] declares the classes the bundle's definitions
//! name, so that the container can reflect them.
//!
//! Upstream: none

use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

use crate::classes::{
    BROADCAST_LISTENER, BROADCASTER_INTERFACE, ID_ACCESSOR, IMUX_BROADCASTER, MERCURE_BROADCASTER,
    MERCURE_STREAM_SOURCE_RENDERER, REQUEST_LISTENER, TURBO_STREAM_LISTEN_RENDERER,
    TWIG_BROADCASTER,
};
use crate::stream_source_renderer_interface::CLASS as STREAM_SOURCE_RENDERER_INTERFACE;
use crate::turbo_frame::TurboFrame;
use crate::twig::turbo_runtime::CLASS as TURBO_RUNTIME;
use crate::twig::turbo_stream_listen_renderer_interface::CLASS as TURBO_STREAM_LISTEN_RENDERER_INTERFACE;
use crate::twig::twig_extension::CLASS as TWIG_EXTENSION;

/// Declares to `registry` the classes and interfaces of the bundle's
/// services.
pub fn register_classes(registry: &mut ClassRegistry) {
    for interface in [
        BROADCASTER_INTERFACE,
        STREAM_SOURCE_RENDERER_INTERFACE,
        TURBO_STREAM_LISTEN_RENDERER_INTERFACE,
    ] {
        registry.add_class(ClassMetadata::interface(interface));
    }

    let classes: [(&str, &[&str]); 11] = [
        (TurboFrame::CLASS, &[]),
        (IMUX_BROADCASTER, &[BROADCASTER_INTERFACE]),
        (ID_ACCESSOR, &[]),
        (TWIG_BROADCASTER, &[BROADCASTER_INTERFACE]),
        (MERCURE_BROADCASTER, &[BROADCASTER_INTERFACE]),
        (
            MERCURE_STREAM_SOURCE_RENDERER,
            &[STREAM_SOURCE_RENDERER_INTERFACE],
        ),
        (
            TURBO_STREAM_LISTEN_RENDERER,
            &[TURBO_STREAM_LISTEN_RENDERER_INTERFACE],
        ),
        (TWIG_EXTENSION, &[]),
        (TURBO_RUNTIME, &[]),
        (BROADCAST_LISTENER, &[]),
        (REQUEST_LISTENER, &[]),
    ];
    for (class, interfaces) in classes {
        registry.add_class(ClassMetadata::class(class).with_interfaces(interfaces));
    }
}
