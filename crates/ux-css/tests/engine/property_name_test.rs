//! Port of `Symfony\UX\Css\Tests\Engine\PropertyNameTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/PropertyNameTest.php

use rstest::rstest;
use symfony_ux_css::engine::property_name::to_css;

#[rstest]
#[case::lowercase("color", "color")]
#[case::camel_case("backgroundColor", "background-color")]
#[case::vendor_prefix("WebkitTextFillColor", "-webkit-text-fill-color")]
#[case::microsoft_prefix("msOverflowStyle", "-ms-overflow-style")]
#[case::custom_property("--brandColor", "--brandColor")]
fn testToCss(#[case] property: &str, #[case] expected: &str) {
    assert_eq!(to_css(property), expected);
}
