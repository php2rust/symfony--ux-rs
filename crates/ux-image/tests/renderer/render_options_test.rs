//! Upstream: symfony/ux-image tests/Renderer/RenderOptionsTest.php

use php_value::Value;
use rstest::rstest;
use symfony_ux_image::renderer::{RenderOptions, RenderOptionsArgs};
use symfony_ux_image::{Fit, Layout};

use crate::support::{INVALID_ARGUMENT, assert_error, int, s};

#[test]
fn testBothDimensionsDefaultFitToCover() {
    let options = RenderOptions::new(RenderOptionsArgs {
        width: Some(800),
        height: Some(450),
        ..RenderOptionsArgs::default()
    })
    .unwrap();

    assert_eq!(options.fit, Some(Fit::Cover));
}

#[test]
fn testAPresetDefersTheLayoutDimensionChecksAndTheFitDefault() {
    let without_dimensions = RenderOptions::new(RenderOptionsArgs {
        preset: Some("thumbnail".to_owned()),
        ..RenderOptionsArgs::default()
    })
    .unwrap();
    let with_both_dimensions = RenderOptions::new(RenderOptionsArgs {
        width: Some(800),
        height: Some(450),
        preset: Some("boxed".to_owned()),
        ..RenderOptionsArgs::default()
    })
    .unwrap();

    assert_eq!(
        (
            without_dimensions.preset.as_deref(),
            with_both_dimensions.fit
        ),
        (Some("thumbnail"), None)
    );
}

#[test]
fn testOnlyAWidthLeavesFitNull() {
    let options = RenderOptions::new(RenderOptionsArgs {
        layout: Layout::Fixed,
        width: Some(800),
        ..RenderOptionsArgs::default()
    })
    .unwrap();

    assert_eq!(options.fit, None);
}

#[test]
fn testOnlyAHeightLeavesFitNull() {
    let options = RenderOptions::new(RenderOptionsArgs {
        layout: Layout::FullWidth,
        height: Some(450),
        ..RenderOptionsArgs::default()
    })
    .unwrap();

    assert_eq!(options.fit, None);
}

#[test]
fn testAnExplicitFitIsNeverOverridden() {
    let options = RenderOptions::new(RenderOptionsArgs {
        width: Some(800),
        height: Some(450),
        fit: Some(Fit::Contain),
        ..RenderOptionsArgs::default()
    })
    .unwrap();

    assert_eq!(options.fit, Some(Fit::Contain));
}

#[rstest]
#[case::zero_width(
    Some(0),
    Some(300),
    "The \"width\" option must be a positive integer, 0 given."
)]
#[case::negative_width(Some(-1), Some(300), "The \"width\" option must be a positive integer, -1 given.")]
#[case::zero_height(
    Some(400),
    Some(0),
    "The \"height\" option must be a positive integer, 0 given."
)]
fn testANonPositiveDimensionIsRejectedUpfront(
    #[case] width: Option<i64>,
    #[case] height: Option<i64>,
    #[case] message: &str,
) {
    assert_error(
        RenderOptions::new(RenderOptionsArgs {
            width,
            height,
            ..RenderOptionsArgs::default()
        }),
        INVALID_ARGUMENT,
        message,
    );
}

#[rstest]
#[case::zero(vec![int(400), int(0)], "The \"breakpoints\" option must only contain positive integers, \"0\" given.")]
#[case::negative(vec![int(-5)], "The \"breakpoints\" option must only contain positive integers, \"-5\" given.")]
#[case::not_an_integer(vec![s("800")], "The \"breakpoints\" option must only contain positive integers, \"800\" given.")]
fn testANonPositiveBreakpointIsRejectedUpfront(
    #[case] breakpoints: Vec<Value>,
    #[case] message: &str,
) {
    assert_error(
        RenderOptions::new(RenderOptionsArgs {
            width: Some(400),
            breakpoints: Some(breakpoints),
            ..RenderOptionsArgs::default()
        }),
        INVALID_ARGUMENT,
        message,
    );
}

#[test]
fn testBreakpointsAreDeduplicatedAndSorted() {
    let options = RenderOptions::new(RenderOptionsArgs {
        width: Some(400),
        breakpoints: Some(vec![int(800), int(400), int(800)]),
        ..RenderOptionsArgs::default()
    })
    .unwrap();

    assert_eq!(options.breakpoints, Some(vec![400, 800]));
}
