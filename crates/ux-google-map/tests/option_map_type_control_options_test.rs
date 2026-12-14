//! Port of `Symfony\UX\Map\Bridge\Google\Tests\Option\MapTypeControlOptionsTest`.
//!
//! Upstream: symfony/ux-google-map tests/Option/MapTypeControlOptionsTest.php

use php_value::php_array;
use symfony_ux_google_map::option::{ControlPosition, MapTypeControlOptions, MapTypeControlStyle};

use crate::assert_same;

#[test]
fn testToArray() {
    let options = MapTypeControlOptions::new(
        php_array!["satellite", "hybrid"],
        ControlPosition::BlockEndInlineEnd,
        MapTypeControlStyle::HorizontalBar,
    );

    assert_same(
        &php_array![
            "mapTypeIds" => php_array!["satellite", "hybrid"],
            "position" => 25_i64,
            "style" => 1_i64,
        ],
        &options.to_array(),
    );
}
