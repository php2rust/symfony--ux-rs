//! Port of symfony/ux-icons v3.6.0: icons, their rendering and the local
//! registries. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod command;
pub mod config;
pub mod dependency_injection;
pub mod event_listener;
pub mod exception;
pub mod finder;
pub mod icon;
pub mod icon_cache_warmer;
pub mod icon_factory;
pub mod icon_finder_interface;
pub mod icon_registry_interface;
pub mod icon_renderer;
pub mod icon_renderer_interface;
pub mod iconify;
pub mod registry;
pub mod twig;
pub mod ux_icons_bundle;
