//! Port of `Symfony\UX\Map\Bridge\Google\Tests\Option\ZoomControlOptionsTest`.
//!
//! Upstream: symfony/ux-google-map tests/Option/ZoomControlOptionsTest.php

use php_value::php_array;
use symfony_ux_google_map::option::{ControlPosition, ZoomControlOptions};

use crate::assert_same;

#[test]
fn testToArray() {
    let options = ZoomControlOptions {
        position: ControlPosition::BlockStartInlineEnd,
    };

    assert_same(&php_array!["position" => 16_i64], &options.to_array());
}
