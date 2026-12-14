//! Port of `Symfony\UX\Map\Bridge\Google\Tests\Option\GestureHandlingTest`.
//!
//! Upstream: symfony/ux-google-map tests/Option/GestureHandlingTest.php

use rstest::rstest;
use symfony_ux_google_map::option::GestureHandling;

#[rstest]
#[case::cooperative("cooperative", GestureHandling::Cooperative)]
#[case::greedy("greedy", GestureHandling::Greedy)]
#[case::none("none", GestureHandling::None)]
#[case::auto("auto", GestureHandling::Auto)]
fn testEnumValues(#[case] expected: &str, #[case] gesture_handling: GestureHandling) {
    assert_eq!(expected, gesture_handling.value());
}
