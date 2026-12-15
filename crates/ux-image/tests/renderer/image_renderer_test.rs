//! Upstream: symfony/ux-image tests/Renderer/ImageRendererTest.php

#![expect(
    clippy::disallowed_types,
    reason = "a provider is a shared service (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use symfony_ux_image::provider::NullProvider;
use symfony_ux_image::renderer::{
    ImageRenderer, ImageRendererInterface, LayoutResolver, RenderOptions, RenderOptionsArgs,
    RenderedImage,
};
use symfony_ux_image::{Fit, ImagePresets, Layout};

use crate::fixtures::fake_provider::FakeProvider;
use crate::support::{INVALID_ARGUMENT, assert_error, int, map, map_value, s};

fn options(args: RenderOptionsArgs) -> RenderOptions {
    RenderOptions::new(args).unwrap()
}

fn fixed(width: i64) -> RenderOptions {
    options(RenderOptionsArgs {
        layout: Layout::Fixed,
        width: Some(width),
        ..RenderOptionsArgs::default()
    })
}

fn formats(formats: &[&str]) -> Vec<String> {
    formats.iter().map(|format| (*format).to_owned()).collect()
}

fn renderer() -> ImageRenderer {
    ImageRenderer::with(
        Arc::new(FakeProvider::default()),
        LayoutResolver::default(),
        formats(&["avif", "webp", "jpeg"]),
        None,
        None,
    )
}

fn manual_renderer(list: &[&str]) -> ImageRenderer {
    ImageRenderer::with(
        Arc::new(FakeProvider::new(false)),
        LayoutResolver::default(),
        formats(list),
        None,
        None,
    )
}

fn preset_renderer() -> ImageRenderer {
    let presets = ImagePresets::new(&map([
        (
            "thumbnail",
            map_value([
                ("width", int(200)),
                ("height", int(200)),
                ("quality", int(70)),
                (
                    "operations",
                    map_value([("fake", map_value([("sharpen", int(2))]))]),
                ),
            ]),
        ),
        ("boxed", map_value([("fit", s("contain"))])),
    ]))
    .unwrap();
    ImageRenderer::with(
        Arc::new(FakeProvider::default()),
        LayoutResolver::default(),
        formats(&["avif", "webp", "jpeg"]),
        None,
        Some(presets),
    )
}

fn attr<'a>(rendered: &'a RenderedImage, name: &str) -> &'a str {
    rendered.attribute_str(name).unwrap_or_default()
}

fn types(rendered: &RenderedImage) -> Vec<&str> {
    rendered
        .sources
        .iter()
        .map(|source| source.r#type.as_str())
        .collect()
}

#[test]
fn testAnAutoFormatProviderProducesNoSources() {
    let rendered = renderer()
        .render(
            "hero.jpg",
            "Hero",
            &options(RenderOptionsArgs {
                width: Some(400),
                height: Some(300),
                ..RenderOptionsArgs::default()
            }),
        )
        .unwrap();

    assert_eq!(
        (rendered.sources.len(), attr(&rendered, "alt")),
        (0, "Hero")
    );
}

#[test]
fn testItBuildsASrcsetFromTheDerivedBreakpoints() {
    let rendered = renderer().render("hero.jpg", "", &fixed(400)).unwrap();

    assert_eq!(
        attr(&rendered, "srcset"),
        "/hero.jpg?w=400&fm=auto 400w, /hero.jpg?w=800&fm=auto 800w"
    );
}

#[test]
fn testSrcsetEntriesCarryAPerBreakpointHeightWhenTheRatioIsKnown() {
    let rendered = renderer()
        .render(
            "hero.jpg",
            "",
            &options(RenderOptionsArgs {
                layout: Layout::Fixed,
                width: Some(800),
                height: Some(450),
                ..RenderOptionsArgs::default()
            }),
        )
        .unwrap();

    assert_eq!(
        attr(&rendered, "srcset"),
        "/hero.jpg?w=800&fm=auto&h=450&fit=cover 800w, /hero.jpg?w=1600&fm=auto&h=900&fit=cover 1600w"
    );
}

#[test]
fn testFitAndQualityReachTheSrcAndEverySrcsetCandidate() {
    let rendered = renderer()
        .render(
            "hero.jpg",
            "",
            &options(RenderOptionsArgs {
                layout: Layout::Fixed,
                width: Some(400),
                height: Some(300),
                fit: Some(Fit::Contain),
                quality: Some(70),
                ..RenderOptionsArgs::default()
            }),
        )
        .unwrap();

    assert_eq!(
        (attr(&rendered, "src"), attr(&rendered, "srcset")),
        (
            "/hero.jpg?w=400&fm=auto&h=300&fit=contain&q=70",
            "/hero.jpg?w=400&fm=auto&h=300&fit=contain&q=70 400w, /hero.jpg?w=800&fm=auto&h=600&fit=contain&q=70 800w"
        )
    );
}

fn full_width(format: Option<&str>) -> RenderOptions {
    options(RenderOptionsArgs {
        layout: Layout::FullWidth,
        height: Some(600),
        format: format.map(str::to_owned),
        ..RenderOptionsArgs::default()
    })
}

#[test]
fn testSrcsetEntriesCarryNoHeightWhenTheRatioIsUnknown() {
    let rendered = renderer()
        .render("hero.jpg", "", &full_width(None))
        .unwrap();

    assert!(!attr(&rendered, "srcset").contains("&h="));
}

#[test]
fn testSrcAndSrcsetAgreeOnCarryingNoHeightWhenTheRatioIsUnknown() {
    let rendered = renderer()
        .render("hero.jpg", "", &full_width(None))
        .unwrap();

    assert_eq!(
        (
            attr(&rendered, "src").contains("h="),
            attr(&rendered, "srcset").contains("&h=")
        ),
        (false, false)
    );
}

#[test]
fn testItCarriesTheLayoutSizesAndStyle() {
    let rendered = renderer()
        .render(
            "hero.jpg",
            "",
            &options(RenderOptionsArgs {
                width: Some(800),
                height: Some(450),
                ..RenderOptionsArgs::default()
            }),
        )
        .unwrap();

    assert_eq!(
        (attr(&rendered, "sizes"), rendered.style("aspect-ratio")),
        ("(min-width: 800px) 800px, 100vw", Some("800 / 450"))
    );
}

#[test]
fn testTheCssObjectFitMirrorsTheRequestedFitSoTheProviderCropIsNotRedoneByTheBrowser() {
    let rendered = renderer()
        .render(
            "hero.jpg",
            "",
            &options(RenderOptionsArgs {
                width: Some(400),
                height: Some(400),
                fit: Some(Fit::Contain),
                ..RenderOptionsArgs::default()
            }),
        )
        .unwrap();

    assert_eq!(rendered.style("object-fit"), Some("contain"));
}

#[test]
fn testAnExplicitObjectFitStillWinsOverTheOneDerivedFromFit() {
    let rendered = renderer()
        .render(
            "hero.jpg",
            "",
            &options(RenderOptionsArgs {
                width: Some(400),
                height: Some(400),
                fit: Some(Fit::Contain),
                object_fit: Some("none".to_owned()),
                ..RenderOptionsArgs::default()
            }),
        )
        .unwrap();

    assert_eq!(rendered.style("object-fit"), Some("none"));
}

#[test]
fn testWithoutAFitTheCssStillDefaultsToCover() {
    let rendered = renderer()
        .render("hero.jpg", "", &full_width(None))
        .unwrap();

    assert_eq!(rendered.style("object-fit"), Some("cover"));
}

#[test]
fn testAnImageIsOnlyLazyLoadedByDefault() {
    let rendered = renderer()
        .render(
            "hero.jpg",
            "",
            &options(RenderOptionsArgs {
                width: Some(800),
                ..RenderOptionsArgs::default()
            }),
        )
        .unwrap();

    assert_eq!(
        (
            attr(&rendered, "loading"),
            rendered.attribute("fetchpriority"),
            rendered.attribute("decoding")
        ),
        ("lazy", None, None)
    );
}

#[test]
fn testPriorityLoadsEagerlyWithAHighFetchPriority() {
    let rendered = renderer()
        .render(
            "hero.jpg",
            "",
            &options(RenderOptionsArgs {
                width: Some(800),
                priority: true,
                ..RenderOptionsArgs::default()
            }),
        )
        .unwrap();

    assert_eq!(
        (
            attr(&rendered, "loading"),
            attr(&rendered, "fetchpriority"),
            rendered.attribute("decoding")
        ),
        ("eager", "high", None)
    );
}

#[test]
fn testAnImgNeverHasSourcesAndFallsBackToTheLastFormatWhenTheProviderDoesNotNegotiate() {
    let rendered = manual_renderer(&["avif", "webp", "jpeg"])
        .render("hero.jpg", "", &fixed(400))
        .unwrap();

    assert_eq!(
        (
            rendered.sources.len(),
            attr(&rendered, "src").contains("fm=jpeg"),
            attr(&rendered, "srcset").contains("fm=avif")
        ),
        (0, true, false)
    );
}

#[test]
fn testAPictureHasOneSourcePerConfiguredFormat() {
    let rendered = manual_renderer(&["avif", "webp", "jpeg"])
        .render_picture("hero.jpg", "", &fixed(400))
        .unwrap();

    assert_eq!(
        (
            types(&rendered),
            rendered.sources[0].srcset.contains("fm=avif"),
            attr(&rendered, "src").contains("fm=jpeg"),
            attr(&rendered, "srcset").contains("fm=jpeg")
        ),
        (
            vec!["image/avif", "image/webp", "image/jpeg"],
            true,
            true,
            true
        )
    );
}

#[test]
fn testFormatsAreIntersectedWithWhatTheProviderSupports() {
    let rendered = manual_renderer(&["avif", "tiff", "jpeg"])
        .render_picture("hero.jpg", "", &fixed(400))
        .unwrap();

    assert_eq!(rendered.sources.len(), 2);
}

#[test]
fn testTheSourceOrderComesFromTheConfiguredFormatsNotTheProvider() {
    let rendered = manual_renderer(&["jpeg", "avif"])
        .render_picture("hero.jpg", "", &fixed(400))
        .unwrap();

    assert_eq!(
        (types(&rendered), attr(&rendered, "src").contains("fm=avif")),
        (vec!["image/jpeg", "image/avif"], true)
    );
}

#[test]
fn testItThrowsWhenTheConfiguredFormatsAndTheProviderShareNothing() {
    assert_error(
        manual_renderer(&["tiff", "heic"]).render("hero.jpg", "", &fixed(400)),
        "Symfony\\UX\\Image\\Exception\\LogicException",
        "None of the configured formats (\"tiff\", \"heic\") are supported by the \"fake\" provider (supported: \"avif\", \"webp\", \"jpeg\").",
    );
}

fn fixed_format(format: &str) -> RenderOptions {
    options(RenderOptionsArgs {
        layout: Layout::Fixed,
        width: Some(400),
        format: Some(format.to_owned()),
        ..RenderOptionsArgs::default()
    })
}

#[test]
fn testAnExplicitFormatPinsTheOutputAndSuppressesTheAutoFormat() {
    let rendered = renderer()
        .render("hero.jpg", "", &fixed_format("webp"))
        .unwrap();

    assert_eq!(
        (
            rendered.sources.len(),
            attr(&rendered, "src").contains("fm=webp"),
            attr(&rendered, "srcset").contains("fm=webp"),
            attr(&rendered, "srcset").contains("fm=auto")
        ),
        (0, true, true, false)
    );
}

#[test]
fn testAnExplicitFormatSuppressesThePictureSourcesToo() {
    let rendered = manual_renderer(&["avif", "webp", "jpeg"])
        .render_picture("hero.jpg", "", &fixed_format("jpeg"))
        .unwrap();

    assert_eq!(
        (
            rendered.sources.len(),
            attr(&rendered, "src").contains("fm=jpeg")
        ),
        (0, true)
    );
}

#[test]
fn testItRejectsAnExplicitFormatTheProviderCannotProduce() {
    assert_error(
        renderer().render(
            "hero.jpg",
            "",
            &options(RenderOptionsArgs {
                width: Some(400),
                format: Some("tiff".to_owned()),
                ..RenderOptionsArgs::default()
            }),
        ),
        INVALID_ARGUMENT,
        "The image format \"tiff\" is not supported by the \"fake\" provider (supported: \"avif\", \"webp\", \"jpeg\").",
    );
}

#[test]
fn testAPictureHasOneSourcePerFormatEvenWhenTheProviderNegotiatesTheFormat() {
    let rendered = renderer()
        .render_picture("hero.jpg", "", &fixed(400))
        .unwrap();

    let srcsets: Vec<&str> = rendered
        .sources
        .iter()
        .map(|source| source.srcset.as_str())
        .collect();
    assert_eq!(
        (
            types(&rendered),
            attr(&rendered, "src").contains("fm=jpeg"),
            srcsets.join(" ").contains("fm=auto")
        ),
        (vec!["image/avif", "image/webp", "image/jpeg"], true, false)
    );
}

#[test]
fn testANullProviderPictureHasNoSource() {
    let null_renderer = ImageRenderer::new(Arc::new(NullProvider), LayoutResolver::default());

    let rendered = null_renderer
        .render_picture(
            "/uploads/hero.jpg",
            "Hero",
            &options(RenderOptionsArgs {
                width: Some(800),
                ..RenderOptionsArgs::default()
            }),
        )
        .unwrap();

    assert_eq!(
        (rendered.sources.len(), attr(&rendered, "src")),
        (0, "/uploads/hero.jpg")
    );
}

#[test]
fn testTheNullProviderRendersTheOriginalImageWithoutASrcset() {
    let null_renderer = ImageRenderer::new(Arc::new(NullProvider), LayoutResolver::default());

    let rendered = null_renderer
        .render(
            "/uploads/hero.jpg",
            "Hero",
            &options(RenderOptionsArgs {
                width: Some(800),
                height: Some(450),
                format: Some("webp".to_owned()),
                ..RenderOptionsArgs::default()
            }),
        )
        .unwrap();

    assert_eq!(
        (
            rendered.sources.len(),
            attr(&rendered, "src"),
            rendered.attribute("srcset"),
            rendered.attribute("sizes"),
            attr(&rendered, "width"),
            attr(&rendered, "height"),
            rendered.style("aspect-ratio")
        ),
        (
            0,
            "/uploads/hero.jpg",
            None,
            None,
            "800",
            "450",
            Some("800 / 450")
        )
    );
}

fn with_operations(operations: php_value::PhpArray) -> RenderOptions {
    options(RenderOptionsArgs {
        width: Some(400),
        operations,
        ..RenderOptionsArgs::default()
    })
}

#[test]
fn testItPassesOnlyTheActiveProviderOperations() {
    let rendered = renderer()
        .render(
            "hero.jpg",
            "",
            &options(RenderOptionsArgs {
                layout: Layout::Fixed,
                width: Some(400),
                operations: map([
                    ("fake", map_value([("sharpen", int(3))])),
                    ("cloudflare", map_value([("gravity", s("auto"))])),
                ]),
                ..RenderOptionsArgs::default()
            }),
        )
        .unwrap();

    assert_eq!(
        (
            attr(&rendered, "src").contains("sharpen=3"),
            attr(&rendered, "src").contains("gravity")
        ),
        (true, false)
    );
}

#[test]
fn testItRejectsAnUnknownOperationForTheActiveProvider() {
    assert_error(
        renderer().render(
            "hero.jpg",
            "",
            &with_operations(map([("fake", map_value([("gravity", s("auto"))]))])),
        ),
        INVALID_ARGUMENT,
        "The image operation \"gravity\" is not supported by the \"fake\" provider (supported: \"sharpen\").",
    );
}

#[test]
fn testItRejectsAnOperationsBlockThatIsNotAMap() {
    assert_error(
        renderer().render(
            "hero.jpg",
            "",
            &with_operations(map([("fake", s("invalid"))])),
        ),
        INVALID_ARGUMENT,
        "The \"operations.fake\" option must be a map of operation names to values, \"string\" given.",
    );
}

fn layout_only(layout: Layout) -> Result<RenderOptions, symfony_ux_image::Error> {
    RenderOptions::new(RenderOptionsArgs {
        layout,
        ..RenderOptionsArgs::default()
    })
}

#[test]
fn testItRejectsAFixedLayoutWithoutAWidth() {
    assert_error(
        layout_only(Layout::Fixed),
        INVALID_ARGUMENT,
        "The \"fixed\" layout requires a width.",
    );
}

#[test]
fn testItRejectsAConstrainedLayoutWithoutAWidth() {
    assert_error(
        layout_only(Layout::Constrained),
        INVALID_ARGUMENT,
        "The \"constrained\" layout requires a width.",
    );
}

#[test]
fn testItRejectsAFullWidthLayoutWithoutAHeight() {
    assert_error(
        layout_only(Layout::FullWidth),
        INVALID_ARGUMENT,
        "The \"full-width\" layout requires a height.",
    );
}

#[test]
fn testFullWidthLayoutDoesNotRequireAWidth() {
    assert_eq!(full_width(None).width, None);
}

#[test]
fn testFullWidthRendersWithoutAWidth() {
    let rendered = renderer()
        .render("hero.jpg", "", &full_width(None))
        .unwrap();

    assert_eq!(
        (
            attr(&rendered, "srcset").is_empty(),
            attr(&rendered, "srcset").contains("6016w"),
            attr(&rendered, "sizes"),
            rendered.attribute("width"),
            rendered.style("height")
        ),
        (false, true, "100vw", None, Some("600px"))
    );
}

#[test]
fn testFullWidthSrcDoesNotFallBackToTheTopOfTheResolutionLadder() {
    let rendered = renderer()
        .render("hero.jpg", "", &full_width(Some("webp")))
        .unwrap();

    assert_eq!(attr(&rendered, "src"), "/hero.jpg?fm=webp");
}

#[test]
fn testFixedAndConstrainedSrcKeepTheirOwnWidthRegardlessOfTheFullWidthFallback() {
    let fixed = renderer().render("hero.jpg", "", &fixed(400)).unwrap();
    let constrained = renderer()
        .render(
            "hero.jpg",
            "",
            &options(RenderOptionsArgs {
                layout: Layout::Constrained,
                width: Some(400),
                ..RenderOptionsArgs::default()
            }),
        )
        .unwrap();

    assert_eq!(
        (
            attr(&fixed, "src").contains("w=400"),
            attr(&constrained, "src").contains("w=400")
        ),
        (true, true)
    );
}

fn preset(name: &str, args: RenderOptionsArgs) -> RenderOptions {
    options(RenderOptionsArgs {
        preset: Some(name.to_owned()),
        ..args
    })
}

#[test]
fn testAPresetFillsTheRenderOptions() {
    let rendered = preset_renderer()
        .render(
            "hero.jpg",
            "Hero",
            &preset("thumbnail", RenderOptionsArgs::default()),
        )
        .unwrap();

    assert_eq!(
        (
            attr(&rendered, "width"),
            attr(&rendered, "height"),
            attr(&rendered, "src")
        ),
        (
            "200",
            "200",
            "/hero.jpg?w=200&fm=auto&h=200&fit=cover&q=70&sharpen=2"
        )
    );
}

#[test]
fn testAnExplicitOptionWinsOverThePreset() {
    let rendered = preset_renderer()
        .render(
            "hero.jpg",
            "Hero",
            &preset(
                "thumbnail",
                RenderOptionsArgs {
                    width: Some(300),
                    operations: map([("fake", map_value([("sharpen", int(5))]))]),
                    ..RenderOptionsArgs::default()
                },
            ),
        )
        .unwrap();

    assert_eq!(
        attr(&rendered, "src"),
        "/hero.jpg?w=300&fm=auto&h=200&fit=cover&q=70&sharpen=5"
    );
}

#[test]
fn testThePresetFitWinsOverTheCoverDefaultOfBothDimensions() {
    let rendered = preset_renderer()
        .render(
            "hero.jpg",
            "Hero",
            &preset(
                "boxed",
                RenderOptionsArgs {
                    width: Some(400),
                    height: Some(400),
                    ..RenderOptionsArgs::default()
                },
            ),
        )
        .unwrap();

    assert!(attr(&rendered, "src").contains("fit=contain"));
}

#[test]
fn testAPresetIsAppliedWithTheNullProvider() {
    let presets =
        ImagePresets::new(&map([("thumbnail", map_value([("width", int(200))]))])).unwrap();
    let null_renderer = ImageRenderer::with(
        Arc::new(NullProvider),
        LayoutResolver::default(),
        ImageRenderer::default_formats(),
        None,
        Some(presets),
    );

    let rendered = null_renderer
        .render(
            "/uploads/hero.jpg",
            "Hero",
            &preset("thumbnail", RenderOptionsArgs::default()),
        )
        .unwrap();

    assert_eq!(
        (attr(&rendered, "src"), attr(&rendered, "width")),
        ("/uploads/hero.jpg", "200")
    );
}

#[test]
fn testAnUnknownPresetIsRejected() {
    assert_error(
        preset_renderer().render(
            "hero.jpg",
            "Hero",
            &preset("thumbnial", RenderOptionsArgs::default()),
        ),
        INVALID_ARGUMENT,
        "The image preset \"thumbnial\" does not exist (defined: \"thumbnail\", \"boxed\").",
    );
}
