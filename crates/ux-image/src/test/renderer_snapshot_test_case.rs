//! `RendererSnapshotTestCase`: snapshot-tests the URL matrix that a
//! provider renders.
//!
//! PHP's test case is an abstract PHPUnit class whose data provider gives
//! a provider and the render options. Here a test calls
//! [`RendererSnapshotTestCase::test_rendered_urls`] and
//! [`RendererSnapshotTestCase::test_rendered_picture_urls`] with the
//! provider, the options and the text of the recorded snapshot.
//!
//! Upstream: symfony/ux-image src/Test/RendererSnapshotTestCase.php

use crate::exception::Error;
use crate::provider::provider_interface::SharedProvider;
use crate::renderer::image_renderer::ImageRenderer;
use crate::renderer::image_renderer_interface::ImageRendererInterface;
use crate::renderer::layout_resolver::LayoutResolver;
use crate::renderer::render_options::RenderOptions;
use crate::renderer::rendered_image::RenderedImage;

/// `abstract class RendererSnapshotTestCase`.
#[derive(Debug, Clone, Copy)]
pub struct RendererSnapshotTestCase;

impl RendererSnapshotTestCase {
    /// `testRenderedUrls()`: renders `/hero.jpg` as an `<img>` and
    /// compares the URLs with `snapshot`.
    ///
    /// # Panics
    ///
    /// When the rendering fails or its URLs are not the snapshot.
    #[track_caller]
    pub fn test_rendered_urls(provider: SharedProvider, options: &RenderOptions, snapshot: &str) {
        let rendered = ImageRenderer::new(provider, LayoutResolver::default()).render(
            "/hero.jpg",
            "Hero",
            options,
        );
        Self::assert_matches_snapshot(rendered, snapshot);
    }

    /// `testRenderedPictureUrls()`: renders `/hero.jpg` as a `<picture>`
    /// and compares the URLs with `snapshot`.
    ///
    /// # Panics
    ///
    /// When the rendering fails or its URLs are not the snapshot.
    #[track_caller]
    pub fn test_rendered_picture_urls(
        provider: SharedProvider,
        options: &RenderOptions,
        snapshot: &str,
    ) {
        let rendered = ImageRenderer::new(provider, LayoutResolver::default()).render_picture(
            "/hero.jpg",
            "Hero",
            options,
        );
        Self::assert_matches_snapshot(rendered, snapshot);
    }

    /// `assertMatchesSnapshot($actual, new TextDriver())`: the text
    /// driver compares with the line endings made "\n".
    #[track_caller]
    fn assert_matches_snapshot(rendered: Result<RenderedImage, Error>, snapshot: &str) {
        let rendered = match rendered {
            Ok(rendered) => rendered,
            Err(error) => panic!("the image does not render: {error}"),
        };
        assert_eq!(Self::format(&rendered), snapshot.replace("\r\n", "\n"));
    }

    /// `format()`: the `src`, then one line per `srcset` candidate, then
    /// the same for each `<source>`.
    fn format(rendered: &RenderedImage) -> String {
        let mut lines = vec![
            "src:".to_owned(),
            rendered.attribute_str("src").unwrap_or_default().to_owned(),
            String::new(),
            "srcset:".to_owned(),
        ];
        lines.extend(
            rendered
                .attribute_str("srcset")
                .unwrap_or_default()
                .split(", ")
                .map(str::to_owned),
        );
        for source in &rendered.sources {
            lines.push(String::new());
            lines.push(format!("source ({}):", source.r#type));
            lines.extend(source.srcset.split(", ").map(str::to_owned));
        }
        lines.join("\n")
    }
}
