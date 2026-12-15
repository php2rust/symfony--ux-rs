//! Upstream: symfony/ux-image tests/Provider/PathEncoderTest.php

use rstest::rstest;
use symfony_ux_image::provider::PathEncoder;

#[rstest]
#[case::plain_path("hero.jpg", "hero.jpg")]
#[case::path_with_subdirectory("images/hero.jpg", "images/hero.jpg")]
#[case::path_with_space("hero image.jpg", "hero%20image.jpg")]
#[case::path_segment_with_question_mark("a?b=1/hero.jpg", "a%3Fb%3D1/hero.jpg")]
#[case::leading_slash_is_stripped("/hero.jpg", "hero.jpg")]
#[case::multiple_leading_slashes("///hero.jpg", "hero.jpg")]
#[case::leading_slash_with_space("/hero image.jpg", "hero%20image.jpg")]
fn testEncode(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(PathEncoder::encode(input), expected);
}
