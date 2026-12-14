//! Port of `Symfony\UX\Map\Bridge\Google\Tests\Option\FullscreenControlOptionsTest`.
//!
//! Upstream: symfony/ux-google-map tests/Option/FullscreenControlOptionsTest.php

use php_value::php_array;
use symfony_ux_google_map::option::{ControlPosition, FullscreenControlOptions};

use crate::assert_same;

#[test]
fn testToArray() {
    let options = FullscreenControlOptions {
        position: ControlPosition::BlockEndInlineCenter,
    };

    assert_same(&php_array!["position" => 24_i64], &options.to_array());
}
