//! `src/Renderer`: the responsive `<img>`/`<picture>` renderer.
//!
//! Upstream: none

pub mod image_renderer;
pub mod image_renderer_interface;
pub mod layout_resolver;
pub mod render_options;
pub mod rendered_image;

pub use image_renderer::ImageRenderer;
pub use image_renderer_interface::{ImageRendererInterface, SharedImageRenderer};
pub use layout_resolver::LayoutResolver;
pub use render_options::{RenderOptions, RenderOptionsArgs};
pub use rendered_image::{AttributeValue, RenderedImage, Source};
