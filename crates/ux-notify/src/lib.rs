//! Port of symfony/ux-notify v3.6.0: native browser notifications from
//! symfony/notifier messages sent through Mercure (the
//! `stream_notifications()` Twig function, the bundle and its extension).
//! See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod dependency_injection;
pub mod notify_bundle;
pub mod service_objects;
pub mod twig;

pub use service_objects::register_classes;
