//! Upstream: symfony/ux-image tests/ImageTransformationTest.php

use php_value::PhpArray;
use rstest::rstest;
use symfony_ux_image::{Fit, ImageTransformation};

use crate::support::{INVALID_ARGUMENT, assert_error};

#[test]
fn testItKeepsTheGivenValues() {
    let t = ImageTransformation::with(
        "hero.jpg",
        Some(800),
        Some(450),
        Some(Fit::Cover),
        Some("webp".to_owned()),
        Some(80),
        PhpArray::new(),
    )
    .unwrap();

    assert_eq!(
        (
            t.path.as_str(),
            t.width,
            t.height,
            t.fit,
            t.format.as_deref(),
            t.quality,
            t.operations
        ),
        (
            "hero.jpg",
            Some(800),
            Some(450),
            Some(Fit::Cover),
            Some("webp"),
            Some(80),
            PhpArray::new()
        )
    );
}

#[test]
fn testItRejectsAnEmptyPath() {
    assert_error(
        ImageTransformation::new(""),
        INVALID_ARGUMENT,
        "The image path must not be empty.",
    );
}

#[rstest]
#[case::parent_segment_at_the_start("../a.jpg")]
#[case::parent_segment_in_the_middle("a/../b.jpg")]
#[case::current_segment_at_the_start("./a.jpg")]
fn testItRejectsADotSegmentPath(#[case] path: &str) {
    assert_error(ImageTransformation::new(path), INVALID_ARGUMENT, "");
}

#[test]
fn testItAcceptsAPathSegmentThatOnlyLooksLikeADotSegment() {
    let t = ImageTransformation::new("a..b/c.jpg").unwrap();

    assert_eq!(t.path, "a..b/c.jpg");
}

#[rstest]
#[case::zero_width(Some(0), None)]
#[case::negative_width(Some(-1), None)]
#[case::zero_height(None, Some(0))]
fn testItRejectsNonPositiveDimensions(#[case] width: Option<i64>, #[case] height: Option<i64>) {
    assert_error(
        ImageTransformation::with("hero.jpg", width, height, None, None, None, PhpArray::new()),
        INVALID_ARGUMENT,
        "",
    );
}

#[test]
fn testItRejectsAQualityOutsideOneToHundred() {
    assert_error(
        ImageTransformation::with(
            "hero.jpg",
            None,
            None,
            None,
            None,
            Some(101),
            PhpArray::new(),
        ),
        INVALID_ARGUMENT,
        "",
    );
}
