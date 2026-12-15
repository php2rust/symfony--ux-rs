//! Upstream: symfony/ux-image tests/Twig/RenderOptionsFactoryTest.php

use symfony_ux_image::twig::render_options_factory::{self, CreateArgs};
use symfony_ux_image::{Fit, Layout};

use crate::support::{INVALID_ARGUMENT, assert_error, int, map, s};

#[test]
fn testItConvertsTheLayoutAndFitStringsToEnums() {
    let options = render_options_factory::create(CreateArgs {
        layout: "fixed".to_owned(),
        width: Some(400),
        fit: Some("contain".to_owned()),
        ..CreateArgs::default()
    })
    .unwrap();

    assert_eq!(
        (options.layout, options.fit),
        (Layout::Fixed, Some(Fit::Contain))
    );
}

#[test]
fn testFitStaysNullWhenNotProvided() {
    let options = render_options_factory::create(CreateArgs {
        width: Some(400),
        ..CreateArgs::default()
    })
    .unwrap();

    assert_eq!(options.fit, None);
}

#[test]
fn testItCarriesAnExplicitFormat() {
    let options = render_options_factory::create(CreateArgs {
        width: Some(400),
        format: Some("webp".to_owned()),
        ..CreateArgs::default()
    })
    .unwrap();

    assert_eq!(options.format.as_deref(), Some("webp"));
}

#[test]
fn testAnUnknownOptionKeyFailsClearly() {
    assert_error(
        render_options_factory::create_from_array(&map([
            ("width", int(400)),
            ("class", s("rounded")),
        ])),
        INVALID_ARGUMENT,
        "Unknown image option \"class\": expected one of \"layout\", \"width\", \"height\", \"fit\", \"format\", \"quality\", \"priority\", \"objectFit\", \"breakpoints\", \"operations\", \"preset\".",
    );
}

#[test]
fn testAnInvalidLayoutFailsClearly() {
    assert_error(
        render_options_factory::create(CreateArgs {
            layout: "not-a-layout".to_owned(),
            width: Some(400),
            ..CreateArgs::default()
        }),
        INVALID_ARGUMENT,
        "Invalid \"layout\" value \"not-a-layout\": expected one of \"fixed\", \"constrained\", \"full-width\".",
    );
}

#[test]
fn testAnInvalidFitFailsClearly() {
    assert_error(
        render_options_factory::create(CreateArgs {
            width: Some(400),
            fit: Some("not-a-fit".to_owned()),
            ..CreateArgs::default()
        }),
        INVALID_ARGUMENT,
        "Invalid \"fit\" value \"not-a-fit\": expected one of \"cover\", \"contain\".",
    );
}

#[test]
fn testScaleDownIsNotAFit() {
    assert_error(
        render_options_factory::create(CreateArgs {
            width: Some(400),
            height: Some(400),
            fit: Some("scale-down".to_owned()),
            ..CreateArgs::default()
        }),
        INVALID_ARGUMENT,
        "Invalid \"fit\" value \"scale-down\": expected one of \"cover\", \"contain\".",
    );
}

#[test]
fn testThePresetIsHandedToTheRenderOptions() {
    let options = render_options_factory::create(CreateArgs {
        width: Some(300),
        fit: Some("contain".to_owned()),
        preset: Some("thumbnail".to_owned()),
        ..CreateArgs::default()
    })
    .unwrap();

    assert_eq!(
        (options.preset.as_deref(), options.width, options.fit),
        (Some("thumbnail"), Some(300), Some(Fit::Contain))
    );
}

#[test]
fn testTheOptionsArrayAcceptsAPreset() {
    let options =
        render_options_factory::create_from_array(&map([("preset", s("thumbnail"))])).unwrap();

    assert_eq!(options.preset.as_deref(), Some("thumbnail"));
}
