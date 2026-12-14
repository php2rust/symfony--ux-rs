//! Port of `Symfony\UX\Map\Bridge\Google\Tests\Option\MapTypeControlStyleTest`.
//!
//! Upstream: symfony/ux-google-map tests/Option/MapTypeControlStyleTest.php

use rstest::rstest;
use symfony_ux_google_map::option::MapTypeControlStyle;

#[rstest]
#[case::default(0, MapTypeControlStyle::Default)]
#[case::dropdown_menu(2, MapTypeControlStyle::DropdownMenu)]
#[case::horizontal_bar(1, MapTypeControlStyle::HorizontalBar)]
fn testEnumValues(#[case] expected: i64, #[case] style: MapTypeControlStyle) {
    assert_eq!(expected, style.value());
}
