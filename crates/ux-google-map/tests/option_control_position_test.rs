//! Port of `Symfony\UX\Map\Bridge\Google\Tests\Option\ControlPositionTest`.
//!
//! Upstream: symfony/ux-google-map tests/Option/ControlPositionTest.php

use rstest::rstest;
use symfony_ux_google_map::option::ControlPosition;

#[rstest]
#[case::block_end_inline_center(24, ControlPosition::BlockEndInlineCenter)]
#[case::block_end_inline_end(25, ControlPosition::BlockEndInlineEnd)]
#[case::block_end_inline_start(23, ControlPosition::BlockEndInlineStart)]
#[case::block_start_inline_center(15, ControlPosition::BlockStartInlineCenter)]
#[case::block_start_inline_end(16, ControlPosition::BlockStartInlineEnd)]
#[case::block_start_inline_start(14, ControlPosition::BlockStartInlineStart)]
#[case::inline_end_block_center(21, ControlPosition::InlineEndBlockCenter)]
#[case::inline_end_block_end(22, ControlPosition::InlineEndBlockEnd)]
#[case::inline_end_block_start(20, ControlPosition::InlineEndBlockStart)]
#[case::inline_start_block_center(17, ControlPosition::InlineStartBlockCenter)]
#[case::inline_start_block_end(19, ControlPosition::InlineStartBlockEnd)]
#[case::inline_start_block_start(18, ControlPosition::InlineStartBlockStart)]
fn testEnumValues(#[case] expected: i64, #[case] position: ControlPosition) {
    assert_eq!(expected, position.value());
}
