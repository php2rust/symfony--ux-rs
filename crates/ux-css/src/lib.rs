//! Port of symfony/ux-css v3.9.1: write styles in Twig templates with
//! `css()` and `cva()`, and get atomic CSS. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod cache_warmer;
pub mod css_class_list;
pub mod css_generator;
pub mod cva;
pub mod dependency_injection;
pub mod dumper;
pub mod engine;
pub mod event_listener;
pub mod exception;
mod php;
mod preg;
pub mod reference;
pub mod resources;
pub mod twig;
pub mod ux_css_bundle;
pub mod validation;
