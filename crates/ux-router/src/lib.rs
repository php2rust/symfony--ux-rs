//! Port of symfony/ux-router v3.6.0: dumps the Symfony routes as
//! JavaScript and TypeScript files for `@symfony/ux-router`. See
//! README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod cache_warmer;
pub mod command;
pub mod config;
pub mod dependency_injection;
pub mod error;
pub mod event_listener;
pub mod javascript_regex_converter;
mod json;
pub mod route_filter;
pub mod route_normalizer;
pub mod routes_dumper;
pub mod type_script_route_printer;
pub mod ux_router_bundle;
