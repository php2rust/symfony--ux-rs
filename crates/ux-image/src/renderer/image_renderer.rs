//! `ImageRenderer`: builds the srcset, sizes and style of an image
//! through the active provider.
//!
//! Upstream: symfony/ux-image src/Renderer/ImageRenderer.php

use php_value::Value;

use crate::exception::Error;
use crate::fit::Fit;
use crate::image_presets::{ImagePresets, TransformationOptions};
use crate::image_url_generator::{GenerateOptions, ImageUrlGenerator};
use crate::provider::null_provider::NullProvider;
use crate::provider::provider_interface::SharedProvider;
use crate::renderer::image_renderer_interface::ImageRendererInterface;
use crate::renderer::layout_resolver::LayoutResolver;
use crate::renderer::render_options::{RenderOptions, RenderOptionsArgs};
use crate::renderer::rendered_image::{AttributeValue, RenderedImage, Source};

/// `final class ImageRenderer`.
#[derive(Debug, Clone)]
pub struct ImageRenderer {
    provider: SharedProvider,
    layout_resolver: LayoutResolver,
    formats: Vec<String>,
    url_generator: ImageUrlGenerator,
    presets: ImagePresets,
}

type Attributes = Vec<(String, AttributeValue)>;

impl ImageRenderer {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Renderer\\ImageRenderer";

    /// The default `$formats`.
    pub fn default_formats() -> Vec<String> {
        ["avif", "webp", "jpeg"].map(str::to_owned).to_vec()
    }

    /// `new ImageRenderer($provider, $layoutResolver)`.
    pub fn new(provider: SharedProvider, layout_resolver: LayoutResolver) -> Self {
        Self::with(
            provider,
            layout_resolver,
            Self::default_formats(),
            None,
            None,
        )
    }

    /// `new ImageRenderer($provider, $layoutResolver, $formats,
    /// $urlGenerator, $presets)`.
    pub fn with(
        provider: SharedProvider,
        layout_resolver: LayoutResolver,
        formats: Vec<String>,
        url_generator: Option<ImageUrlGenerator>,
        presets: Option<ImagePresets>,
    ) -> Self {
        let url_generator =
            url_generator.unwrap_or_else(|| ImageUrlGenerator::new(provider.clone()));
        Self {
            provider,
            layout_resolver,
            formats,
            url_generator,
            presets: presets.unwrap_or_default(),
        }
    }

    fn render_element(
        &self,
        src: &str,
        alt: &str,
        options: &RenderOptions,
        picture: bool,
    ) -> Result<RenderedImage, Error> {
        let applied = self.apply_preset(options)?;
        let options = applied.as_ref().unwrap_or(options);

        if self.provider.is::<NullProvider>() {
            let mut attributes = vec![
                ("src".to_owned(), AttributeValue::String(src.to_owned())),
                ("alt".to_owned(), AttributeValue::String(alt.to_owned())),
            ];
            attributes.extend(self.common_attributes(options));
            return Ok(RenderedImage::new(Vec::new(), attributes));
        }

        let breakpoints = options.breakpoints.clone().unwrap_or_else(|| {
            self.layout_resolver
                .breakpoints(options.layout, options.width)
        });
        let ratio = Self::resolve_ratio(options);

        let pinned = options.format.clone();
        let formats = match &pinned {
            Some(pinned) => vec![pinned.clone()],
            None if !picture && self.provider.supports_auto_format() => vec!["auto".to_owned()],
            None => self.resolve_formats()?,
        };

        let mut sources = Vec::new();
        let mut fallback_srcset = None;
        if picture && pinned.is_none() {
            for format in &formats {
                let srcset = self.build_srcset(src, &breakpoints, format, options, ratio)?;
                sources.push(Source {
                    r#type: format!("image/{format}"),
                    srcset: srcset.clone(),
                });
                fallback_srcset = Some(srcset);
            }
        }

        let fallback_format = formats.last().cloned().unwrap_or_default();
        let fallback_srcset = match fallback_srcset {
            Some(srcset) => srcset,
            None => self.build_srcset(src, &breakpoints, &fallback_format, options, ratio)?,
        };

        // "src" must match the srcset candidates for bots/crawlers that ignore srcset: no width fallback, no height without a known ratio.
        let src_url = self.url_generator.generate(
            src,
            GenerateOptions {
                width: options.width,
                height: ratio.and(options.height),
                fit: options.fit,
                format: Some(fallback_format),
                quality: options.quality,
                operations: options.operations.clone(),
                preset: None,
            },
        )?;
        let mut attributes = vec![
            ("src".to_owned(), AttributeValue::String(src_url)),
            ("alt".to_owned(), AttributeValue::String(alt.to_owned())),
            ("srcset".to_owned(), AttributeValue::String(fallback_srcset)),
        ];
        if let Some(sizes) = self.layout_resolver.sizes(options.layout, options.width) {
            attributes.push(("sizes".to_owned(), AttributeValue::String(sizes)));
        }
        attributes.extend(self.common_attributes(options));
        Ok(RenderedImage::new(sources, attributes))
    }

    fn common_attributes(&self, options: &RenderOptions) -> Attributes {
        let string = |name: &str, value: String| (name.to_owned(), AttributeValue::String(value));
        let mut attributes = vec![string(
            "loading",
            if options.priority { "eager" } else { "lazy" }.to_owned(),
        )];
        if options.priority {
            attributes.push(string("fetchpriority", "high".to_owned()));
        }
        if let Some(width) = options.width {
            attributes.push(string("width", width.to_string()));
        }
        if let Some(height) = options.height {
            attributes.push(string("height", height.to_string()));
        }
        let object_fit = options
            .object_fit
            .as_deref()
            .or_else(|| options.fit.map(Fit::value))
            .unwrap_or("cover");
        attributes.push((
            "style".to_owned(),
            AttributeValue::Map(self.layout_resolver.style(
                options.layout,
                options.width,
                options.height,
                object_fit,
            )),
        ));
        attributes
    }

    fn resolve_formats(&self) -> Result<Vec<String>, Error> {
        let supported = self.provider.get_supported_formats();
        let mut formats: Vec<String> = Vec::new();
        for format in &self.formats {
            if supported.contains(format) {
                formats.push(format.clone());
            }
        }
        if formats.is_empty() {
            return Err(Error::logic(format!(
                "None of the configured formats (\"{}\") are supported by the \"{}\" provider (supported: \"{}\").",
                self.formats.join("\", \""),
                self.provider.get_name(),
                supported.join("\", \"")
            )));
        }
        Ok(formats)
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "PHP's (int) round($breakpoint * $ratio)"
    )]
    fn build_srcset(
        &self,
        src: &str,
        breakpoints: &[i64],
        format: &str,
        options: &RenderOptions,
        ratio: Option<f64>,
    ) -> Result<String, Error> {
        // Browsers always fetch from srcset over src, so a height-less candidate would make "fit" a no-op here.
        let mut entries = Vec::new();
        for &breakpoint in breakpoints {
            let height = ratio.map(|ratio| ((breakpoint as f64 * ratio).round() as i64).max(1));
            let url = self.url_generator.generate(
                src,
                GenerateOptions {
                    width: Some(breakpoint),
                    height,
                    fit: options.fit,
                    format: Some(format.to_owned()),
                    quality: options.quality,
                    operations: options.operations.clone(),
                    preset: None,
                },
            )?;
            entries.push(format!("{url} {breakpoint}w"));
        }
        Ok(entries.join(", "))
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP's int / int division gives a float"
    )]
    fn resolve_ratio(options: &RenderOptions) -> Option<f64> {
        match (options.width, options.height) {
            (Some(width), Some(height)) => Some(height as f64 / width as f64),
            _ => None,
        }
    }

    fn apply_preset(&self, options: &RenderOptions) -> Result<Option<RenderOptions>, Error> {
        let Some(preset) = &options.preset else {
            return Ok(None);
        };
        let transformation = self.presets.merge(
            preset,
            TransformationOptions {
                width: options.width,
                height: options.height,
                fit: options.fit,
                format: options.format.clone(),
                quality: options.quality,
                operations: options.operations.clone(),
            },
        )?;
        RenderOptions::new(RenderOptionsArgs {
            layout: options.layout,
            width: transformation.width,
            height: transformation.height,
            fit: transformation.fit,
            format: transformation.format,
            quality: transformation.quality,
            priority: options.priority,
            object_fit: options.object_fit.clone(),
            breakpoints: options
                .breakpoints
                .as_ref()
                .map(|list| list.iter().copied().map(Value::Int).collect()),
            operations: transformation.operations,
            preset: None,
        })
        .map(Some)
    }
}

impl ImageRendererInterface for ImageRenderer {
    fn render(
        &self,
        src: &str,
        alt: &str,
        options: &RenderOptions,
    ) -> Result<RenderedImage, Error> {
        self.render_element(src, alt, options, false)
    }

    fn render_picture(
        &self,
        src: &str,
        alt: &str,
        options: &RenderOptions,
    ) -> Result<RenderedImage, Error> {
        self.render_element(src, alt, options, true)
    }
}
