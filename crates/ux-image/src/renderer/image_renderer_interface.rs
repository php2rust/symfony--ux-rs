//! `ImageRendererInterface`.
//!
//! Upstream: symfony/ux-image src/Renderer/ImageRendererInterface.php

#![expect(
    clippy::disallowed_types,
    reason = "providers, factories and renderers are shared services (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use crate::exception::Error;
use crate::renderer::render_options::RenderOptions;
use crate::renderer::rendered_image::RenderedImage;

/// `ImageRendererInterface::class`.
pub const IMAGE_RENDERER_INTERFACE: &str = "Symfony\\UX\\Image\\Renderer\\ImageRendererInterface";

/// `interface ImageRendererInterface`.
pub trait ImageRendererInterface: fmt::Debug + Send + Sync {
    /// Renders a single `<img>`, in the format the provider negotiates, or
    /// in the last configured format.
    fn render(&self, src: &str, alt: &str, options: &RenderOptions)
    -> Result<RenderedImage, Error>;

    /// Renders a `<picture>` with one `<source>` per configured format,
    /// whatever the provider.
    fn render_picture(
        &self,
        src: &str,
        alt: &str,
        options: &RenderOptions,
    ) -> Result<RenderedImage, Error>;
}

/// A renderer service.
pub type SharedImageRenderer = Arc<dyn ImageRendererInterface>;
