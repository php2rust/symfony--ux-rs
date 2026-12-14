//! src/Twig: the `ux_pagination` function and the theme renderer.
//!
//! Upstream: none

pub mod callables;
pub mod pagination_extension;
pub mod pagination_renderer;

pub use pagination_extension::PaginationExtension;
pub use pagination_renderer::{PaginationRenderer, RenderOptions};
