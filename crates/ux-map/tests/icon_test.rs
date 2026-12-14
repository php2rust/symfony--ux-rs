//! Port of `Symfony\UX\Map\Tests\IconTest`.
//!
//! Upstream: symfony/ux-map tests/IconTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_ux_map::icon::icon::{Icon, SVG_ICON, URL_ICON, UX_ICON};

use crate::support::{assert_same, expect_error};

/// `provideIcons()`: the icon, its class and its array form.
fn provide_icons(name: &str) -> (Icon, &'static str, PhpArray) {
    match name {
        "url" => (
            Icon::url("https://image.png")
                .width(12)
                .unwrap()
                .height(12)
                .unwrap(),
            URL_ICON,
            php_array!["type" => "url", "width" => 12_i64, "height" => 12_i64, "url" => "https://image.png"],
        ),
        "svg" => (
            Icon::svg("<svg></svg>"),
            SVG_ICON,
            php_array!["type" => "svg", "width" => 24_i64, "height" => 24_i64, "html" => "<svg></svg>"],
        ),
        _ => (
            Icon::ux("bi:heart").width(48).unwrap().height(48).unwrap(),
            UX_ICON,
            php_array!["type" => "ux-icon", "width" => 48_i64, "height" => 48_i64, "name" => "bi:heart"],
        ),
    }
}

#[rstest]
#[case::url("url")]
#[case::svg("svg")]
#[case::ux("ux")]
fn testIconConstruction(#[case] name: &str) {
    let (icon, expected_instance, _) = provide_icons(name);
    assert_eq!(expected_instance, icon.class());
}

#[rstest]
#[case::url("url")]
#[case::svg("svg")]
#[case::ux("ux")]
fn testToArray(#[case] name: &str) {
    let (icon, _, expected_to_array) = provide_icons(name);
    assert_same(&expected_to_array, &icon.to_array());
}

#[rstest]
#[case::url("url")]
#[case::svg("svg")]
#[case::ux("ux")]
fn testFromArray(#[case] name: &str) {
    let (icon, _, expected_to_array) = provide_icons(name);
    assert_eq!(
        icon,
        Icon::from_value(&Value::Array(expected_to_array)).unwrap()
    );
}

#[rstest]
#[case::width("width")]
#[case::height("height")]
fn testSvgIconCustomizationMethodsCanNotBeCalled(#[case] method: &str) {
    let icon = Icon::svg("<svg></svg>");
    let result = if method == "width" {
        icon.width(12)
    } else {
        icon.height(12)
    };

    expect_error(
        result,
        "LogicException",
        Some(&format!(
            "Unable to configure the SvgIcon {method}, please configure it in the HTML with the \"{method}\" attribute on the root element instead."
        )),
    );
}
