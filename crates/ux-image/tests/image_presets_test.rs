//! Upstream: symfony/ux-image tests/ImagePresetsTest.php

use php_value::{PhpArray, Value};
use symfony_ux_image::{Fit, ImagePresets, TransformationOptions};

use crate::support::{INVALID_ARGUMENT, assert_error, int, map, map_value, s};

/// `NO_OPTIONS`.
fn no_options() -> TransformationOptions {
    TransformationOptions::default()
}

fn presets(entries: Vec<(&str, Value)>) -> Result<ImagePresets, symfony_ux_image::Error> {
    ImagePresets::new(&map(entries))
}

#[test]
fn testThePresetFillsEveryOptionLeftToNull() {
    let presets = presets(vec![(
        "thumbnail",
        map_value([
            ("width", int(200)),
            ("height", int(150)),
            ("fit", s("contain")),
            ("format", s("webp")),
            ("quality", int(70)),
        ]),
    )])
    .unwrap();

    let options = presets.merge("thumbnail", no_options()).unwrap();

    let expected = TransformationOptions {
        width: Some(200),
        height: Some(150),
        fit: Some(Fit::Contain),
        format: Some("webp".to_owned()),
        quality: Some(70),
        operations: PhpArray::new(),
    };
    assert_eq!(options, expected);
}

#[test]
fn testAGivenOptionWinsOverThePreset() {
    let presets = presets(vec![(
        "thumbnail",
        map_value([("width", int(200)), ("quality", int(70))]),
    )])
    .unwrap();

    let options = presets
        .merge(
            "thumbnail",
            TransformationOptions {
                width: Some(300),
                ..no_options()
            },
        )
        .unwrap();

    assert_eq!((options.width, options.quality), (Some(300), Some(70)));
}

#[test]
fn testOperationsAreMergedPerProviderAndPerOperation() {
    let presets = presets(vec![(
        "vintage",
        map_value([(
            "operations",
            map_value([("fake", map_value([("sharpen", int(2)), ("blur", int(1))]))]),
        )]),
    )])
    .unwrap();
    let given = map([
        ("fake", map_value([("sharpen", int(5))])),
        ("other", map_value([("gravity", s("auto"))])),
    ]);

    let options = presets
        .merge(
            "vintage",
            TransformationOptions {
                operations: given,
                ..no_options()
            },
        )
        .unwrap();

    let expected = map([
        ("fake", map_value([("sharpen", int(5)), ("blur", int(1))])),
        ("other", map_value([("gravity", s("auto"))])),
    ]);
    assert_eq!(options.operations, expected);
}

#[test]
fn testANullOperationKeepsThePresetValue() {
    let presets = presets(vec![(
        "vintage",
        map_value([(
            "operations",
            map_value([("fake", map_value([("sharpen", int(2)), ("blur", int(1))]))]),
        )]),
    )])
    .unwrap();

    let options = presets
        .merge(
            "vintage",
            TransformationOptions {
                operations: map([("fake", map_value([("sharpen", Value::Null)]))]),
                ..no_options()
            },
        )
        .unwrap();

    assert_eq!(
        options.operations,
        map([("fake", map_value([("sharpen", int(2)), ("blur", int(1))]))])
    );
}

#[test]
fn testANullProviderMapKeepsThePresetOperations() {
    let presets = presets(vec![(
        "vintage",
        map_value([(
            "operations",
            map_value([("fake", map_value([("sharpen", int(2))]))]),
        )]),
    )])
    .unwrap();

    let options = presets
        .merge(
            "vintage",
            TransformationOptions {
                operations: map([("fake", Value::Null)]),
                ..no_options()
            },
        )
        .unwrap();

    assert_eq!(
        options.operations,
        map([("fake", map_value([("sharpen", int(2))]))])
    );
}

#[test]
fn testAFitCanBeGivenAsAnEnum() {
    let presets = presets(vec![(
        "boxed",
        map_value([("fit", Fit::Contain.to_value())]),
    )])
    .unwrap();

    let options = presets.merge("boxed", no_options()).unwrap();

    assert_eq!(options.fit, Some(Fit::Contain));
}

#[test]
fn testAnInvalidFitIsRejected() {
    assert_error(
        presets(vec![("boxed", map_value([("fit", s("bogus"))]))]),
        INVALID_ARGUMENT,
        "Invalid \"fit\" value \"bogus\": expected one of \"cover\", \"contain\".",
    );
}

#[test]
fn testAnUnknownPresetOptionIsRejected() {
    assert_error(
        presets(vec![("thumbnail", map_value([("widht", int(200))]))]),
        INVALID_ARGUMENT,
        "Unknown option \"widht\" in the \"thumbnail\" image preset: expected one of \"width\", \"height\", \"fit\", \"format\", \"quality\", \"operations\".",
    );
}

#[test]
fn testAPresetThatIsNotAnArrayIsRejected() {
    assert_error(
        presets(vec![("og", Value::Null)]),
        INVALID_ARGUMENT,
        "The \"og\" image preset must be an array, \"null\" given.",
    );
}

#[test]
fn testAnInvalidPresetOptionTypeIsRejected() {
    assert_error(
        presets(vec![("thumbnail", map_value([("width", s("200"))]))]),
        INVALID_ARGUMENT,
        "The \"width\" option of the \"thumbnail\" image preset must be of type \"int\", \"string\" given.",
    );
}

#[test]
fn testPresetOperationsMustBeAMapOfProviderMaps() {
    assert_error(
        presets(vec![("og", map_value([("operations", s("x"))]))]),
        INVALID_ARGUMENT,
        "The \"operations\" option of the \"og\" image preset must map provider names to operation maps.",
    );
}

#[test]
fn testAnUnknownPresetNamesTheDefinedOnes() {
    let presets = presets(vec![
        ("thumbnail", Value::Array(PhpArray::new())),
        ("og", Value::Array(PhpArray::new())),
    ])
    .unwrap();

    assert_error(
        presets.merge("thumbnial", no_options()),
        INVALID_ARGUMENT,
        "The image preset \"thumbnial\" does not exist (defined: \"thumbnail\", \"og\").",
    );
}

#[test]
fn testAnUnknownPresetSaysWhenNoneIsDefined() {
    assert_error(
        ImagePresets::new(&PhpArray::new())
            .unwrap()
            .merge("thumbnail", no_options()),
        INVALID_ARGUMENT,
        "The image preset \"thumbnail\" does not exist, no preset is defined under \"ux_image.presets\".",
    );
}
