//! Upstream: symfony/ux-image tests/ImageUrlGeneratorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "a provider is a shared service (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_ux_image::provider::{NullProvider, SharedProvider};
use symfony_ux_image::{Fit, GenerateOptions, ImagePresets, ImageUrlGenerator};

use crate::fixtures::fake_provider::FakeProvider;
use crate::support::{INVALID_ARGUMENT, assert_error, int, map, map_value, s};

/// `PRESETS`.
fn presets() -> ImagePresets {
    presets_of(vec![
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
        ("wide", map_value([("width", int(1200))])),
        (
            "boxed",
            map_value([
                ("width", int(400)),
                ("height", int(400)),
                ("fit", s("contain")),
            ]),
        ),
    ])
}

fn presets_of(entries: Vec<(&str, Value)>) -> ImagePresets {
    ImagePresets::new(&map(entries)).unwrap()
}

fn fake() -> SharedProvider {
    Arc::new(FakeProvider::default())
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn ops(entries: Vec<(&str, Value)>) -> PhpArray {
    map(entries)
}

#[test]
fn testItGeneratesOneUrlThroughTheProvider() {
    let url = ImageUrlGenerator::new(fake())
        .generate(
            "og.jpg",
            GenerateOptions {
                width: Some(1200),
                height: Some(630),
                fit: Some(Fit::Cover),
                format: Some("jpeg".to_owned()),
                quality: Some(80),
                ..GenerateOptions::default()
            },
        )
        .unwrap();

    assert_eq!(url, "/og.jpg?w=1200&fm=jpeg&h=630&fit=cover&q=80");
}

#[test]
fn testOnlyTheActiveProviderOperationsAreApplied() {
    let operations = ops(vec![
        ("fake", map_value([("sharpen", int(3))])),
        ("cloudflare", map_value([("gravity", s("auto"))])),
    ]);

    let url = ImageUrlGenerator::new(fake())
        .generate(
            "og.jpg",
            GenerateOptions {
                width: Some(1200),
                operations,
                ..GenerateOptions::default()
            },
        )
        .unwrap();

    assert_eq!(url, "/og.jpg?w=1200&fm=&sharpen=3");
}

#[test]
fn testItRejectsAFormatTheProviderCannotProduce() {
    assert_error(
        ImageUrlGenerator::new(fake()).generate(
            "og.jpg",
            GenerateOptions {
                format: Some("tiff".to_owned()),
                ..GenerateOptions::default()
            },
        ),
        INVALID_ARGUMENT,
        "The image format \"tiff\" is not supported by the \"fake\" provider (supported: \"avif\", \"webp\", \"jpeg\").",
    );
}

#[test]
fn testTheAutoFormatNeedsAProviderThatNegotiatesIt() {
    assert_error(
        ImageUrlGenerator::new(Arc::new(FakeProvider::new(false))).generate(
            "og.jpg",
            GenerateOptions {
                format: Some("auto".to_owned()),
                ..GenerateOptions::default()
            },
        ),
        INVALID_ARGUMENT,
        "The image format \"auto\" is not supported by the \"fake\" provider (supported: \"avif\", \"webp\", \"jpeg\").",
    );
}

#[test]
fn testTheAutoFormatIsAcceptedWhenTheProviderNegotiatesIt() {
    let url = ImageUrlGenerator::new(fake())
        .generate(
            "og.jpg",
            GenerateOptions {
                format: Some("auto".to_owned()),
                ..GenerateOptions::default()
            },
        )
        .unwrap();

    assert_eq!(url, "/og.jpg?fm=auto");
}

#[test]
fn testItRejectsAnOperationTheProviderDoesNotSupport() {
    assert_error(
        ImageUrlGenerator::new(fake()).generate(
            "og.jpg",
            GenerateOptions {
                operations: ops(vec![("fake", map_value([("gravity", s("auto"))]))]),
                ..GenerateOptions::default()
            },
        ),
        INVALID_ARGUMENT,
        "The image operation \"gravity\" is not supported by the \"fake\" provider (supported: \"sharpen\").",
    );
}

#[test]
fn testItRejectsAnOperationsBlockThatIsNotAMap() {
    assert_error(
        ImageUrlGenerator::new(fake()).generate(
            "og.jpg",
            GenerateOptions {
                operations: ops(vec![("fake", s("invalid"))]),
                ..GenerateOptions::default()
            },
        ),
        INVALID_ARGUMENT,
        "The \"operations.fake\" option must be a map of operation names to values, \"string\" given.",
    );
}

#[test]
fn testItRejectsANonPositiveWidth() {
    assert_error(
        ImageUrlGenerator::new(fake()).generate(
            "og.jpg",
            GenerateOptions {
                width: Some(0),
                ..GenerateOptions::default()
            },
        ),
        INVALID_ARGUMENT,
        "The image width must be a positive integer, 0 given.",
    );
}

#[test]
fn testBothDimensionsDefaultTheFitToCover() {
    let url = ImageUrlGenerator::new(fake())
        .generate(
            "og.jpg",
            GenerateOptions {
                width: Some(1200),
                height: Some(630),
                ..GenerateOptions::default()
            },
        )
        .unwrap();

    assert_eq!(url, "/og.jpg?w=1200&fm=&h=630&fit=cover");
}

#[test]
fn testAnOperationsKeyThatIsNotAnInstalledProviderIsRejected() {
    let generator = ImageUrlGenerator::with(
        fake(),
        Some(names(&["null", "fake", "cloudflare"])),
        None,
        None,
    );

    assert_error(
        generator.generate(
            "og.jpg",
            GenerateOptions {
                operations: ops(vec![("cloudfare", map_value([("gravity", s("auto"))]))]),
                ..GenerateOptions::default()
            },
        ),
        INVALID_ARGUMENT,
        "The \"operations\" option has a \"cloudfare\" key, which is not an installed image provider (installed: \"null\", \"fake\", \"cloudflare\").",
    );
}

#[test]
fn testAnOperationsKeyIsCheckedEvenWithTheNullProvider() {
    let generator = ImageUrlGenerator::with(
        Arc::new(NullProvider),
        Some(names(&["null", "cloudflare"])),
        None,
        None,
    );

    assert_error(
        generator.generate(
            "og.jpg",
            GenerateOptions {
                operations: ops(vec![("cloudfare", map_value([("gravity", s("auto"))]))]),
                ..GenerateOptions::default()
            },
        ),
        INVALID_ARGUMENT,
        "The \"operations\" option has a \"cloudfare\" key",
    );
}

#[test]
fn testAnInactiveInstalledProviderKeyIsAccepted() {
    let generator = ImageUrlGenerator::with(
        fake(),
        Some(names(&["null", "fake", "cloudflare"])),
        None,
        None,
    );

    let url = generator
        .generate(
            "og.jpg",
            GenerateOptions {
                operations: ops(vec![("cloudflare", map_value([("gravity", s("auto"))]))]),
                ..GenerateOptions::default()
            },
        )
        .unwrap();

    assert_eq!(url, "/og.jpg?fm=");
}

#[test]
fn testWithoutAKnownProviderListAnyKeyIsAccepted() {
    let url = ImageUrlGenerator::new(fake())
        .generate(
            "og.jpg",
            GenerateOptions {
                operations: ops(vec![("cloudfare", Value::Array(PhpArray::new()))]),
                ..GenerateOptions::default()
            },
        )
        .unwrap();

    assert_eq!(url, "/og.jpg?fm=");
}

#[test]
fn testTheDefaultQualityAppliesWhenNoneIsGiven() {
    let generator = ImageUrlGenerator::with(fake(), None, Some(75), None);

    let url = generator
        .generate(
            "og.jpg",
            GenerateOptions {
                width: Some(800),
                ..GenerateOptions::default()
            },
        )
        .unwrap();

    assert_eq!(url, "/og.jpg?w=800&fm=&q=75");
}

#[test]
fn testAnExplicitQualityWinsOverTheDefault() {
    let generator = ImageUrlGenerator::with(fake(), None, Some(75), None);

    let url = generator
        .generate(
            "og.jpg",
            GenerateOptions {
                width: Some(800),
                quality: Some(90),
                ..GenerateOptions::default()
            },
        )
        .unwrap();

    assert_eq!(url, "/og.jpg?w=800&fm=&q=90");
}

#[test]
fn testTheNullProviderReturnsTheOriginalPath() {
    let url = ImageUrlGenerator::new(Arc::new(NullProvider))
        .generate(
            "/uploads/og.jpg",
            GenerateOptions {
                width: Some(1200),
                format: Some("webp".to_owned()),
                ..GenerateOptions::default()
            },
        )
        .unwrap();

    assert_eq!(url, "/uploads/og.jpg");
}

fn preset(name: &str) -> GenerateOptions {
    GenerateOptions {
        preset: Some(name.to_owned()),
        ..GenerateOptions::default()
    }
}

#[test]
fn testAPresetFillsTheTransformation() {
    let generator = ImageUrlGenerator::with(fake(), None, None, Some(presets()));

    let url = generator.generate("og.jpg", preset("thumbnail")).unwrap();

    assert_eq!(url, "/og.jpg?w=200&fm=&h=200&fit=cover&q=70&sharpen=2");
}

#[test]
fn testAnExplicitValueWinsOverThePreset() {
    let generator = ImageUrlGenerator::with(fake(), None, None, Some(presets()));

    let url = generator
        .generate(
            "og.jpg",
            GenerateOptions {
                width: Some(300),
                operations: ops(vec![("fake", map_value([("sharpen", int(5))]))]),
                ..preset("thumbnail")
            },
        )
        .unwrap();

    assert_eq!(url, "/og.jpg?w=300&fm=&h=200&fit=cover&q=70&sharpen=5");
}

#[test]
fn testThePresetQualityWinsOverTheDefaultOne() {
    let generator = ImageUrlGenerator::with(fake(), None, Some(75), Some(presets()));

    let with_preset_quality = generator.generate("og.jpg", preset("thumbnail")).unwrap();
    let without_preset_quality = generator.generate("og.jpg", preset("wide")).unwrap();

    assert_eq!(
        (
            with_preset_quality.as_str(),
            without_preset_quality.as_str()
        ),
        (
            "/og.jpg?w=200&fm=&h=200&fit=cover&q=70&sharpen=2",
            "/og.jpg?w=1200&fm=&q=75"
        )
    );
}

#[test]
fn testBothDimensionsDefaultTheFitToCoverAfterThePresetIsApplied() {
    let generator = ImageUrlGenerator::with(fake(), None, None, Some(presets()));

    let url = generator
        .generate(
            "og.jpg",
            GenerateOptions {
                height: Some(630),
                ..preset("wide")
            },
        )
        .unwrap();

    assert_eq!(url, "/og.jpg?w=1200&fm=&h=630&fit=cover");
}

#[test]
fn testThePresetFitWinsOverTheCoverDefault() {
    let generator = ImageUrlGenerator::with(fake(), None, None, Some(presets()));

    let url = generator.generate("og.jpg", preset("boxed")).unwrap();

    assert_eq!(url, "/og.jpg?w=400&fm=&h=400&fit=contain");
}

#[test]
fn testAnUnknownPresetIsRejectedEvenWithTheNullProvider() {
    let generator = ImageUrlGenerator::with(Arc::new(NullProvider), None, None, Some(presets()));

    assert_error(
        generator.generate("/uploads/og.jpg", preset("thumbnial")),
        INVALID_ARGUMENT,
        "The image preset \"thumbnial\" does not exist",
    );
}

#[test]
fn testPresetOperationsAreCheckedAgainstTheInstalledProviders() {
    let presets = presets_of(vec![(
        "typo",
        map_value([(
            "operations",
            map_value([("cloudfare", map_value([("gravity", s("auto"))]))]),
        )]),
    )]);
    let generator =
        ImageUrlGenerator::with(fake(), Some(names(&["null", "fake"])), None, Some(presets));

    assert_error(
        generator.generate("og.jpg", preset("typo")),
        INVALID_ARGUMENT,
        "The \"operations\" option has a \"cloudfare\" key, which is not an installed image provider (installed: \"null\", \"fake\").",
    );
}
