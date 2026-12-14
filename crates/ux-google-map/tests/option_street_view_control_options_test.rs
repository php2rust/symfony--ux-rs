//! Port of `Symfony\UX\Map\Bridge\Google\Tests\Option\StreetViewControlOptionsTest`.
//!
//! Upstream: symfony/ux-google-map tests/Option/StreetViewControlOptionsTest.php

use php_value::php_array;
use symfony_ux_google_map::option::{ControlPosition, StreetViewControlOptions};

use crate::assert_same;

#[test]
fn testToArray() {
    let options = StreetViewControlOptions {
        position: ControlPosition::InlineEndBlockCenter,
    };

    assert_same(&php_array!["position" => 21_i64], &options.to_array());
}
