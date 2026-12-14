//! Port of symfony/ux-pagination: offset, lookahead and cursor
//! pagination of arrays, callables and Doctrine queries, with page
//! navigation and URLs, Twig rendering and a bundle.
//!
//! Upstream: none

pub mod exception;
pub mod navigation;
pub mod php;

pub use exception::{Error, Result};
