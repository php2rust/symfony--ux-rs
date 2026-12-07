//! tests/Unit/IconFactoryTest.php: names and assertions are PHPUnit's; the
//! data providers' cases are `#[case]`s.
//!
//! Upstream: symfony/ux-icons tests/Unit/IconFactoryTest.php

use php_value::PhpArray;
use rstest::rstest;
use symfony_ux_icons::icon_factory::IconFactory;

use crate::{fixture, pairs, strings};

const PATH: &str = "<path fill-rule=\"evenodd\" d=\"M7.5 6a4.5 4.5 0 1 1 9 0 4.5 4.5 0 0 1-9 0ZM3.751 20.105a8.25 8.25 0 0 1 16.498 0 .75.75 0 0 1-.437.695A18.683 18.683 0 0 1 12 22.5c-2.786 0-5.433-.608-7.812-1.7a.75.75 0 0 1-.437-.695Z\" clip-rule=\"evenodd\"></path>";

const ATTRIBUTES: [(&str, &str); 4] = [
    ("xmlns", "http://www.w3.org/2000/svg"),
    ("viewBox", "0 0 24 24"),
    ("fill", "currentColor"),
    ("class", "w-6 h-6"),
];

// CSS in `<style>` bodies: constants, as clippy reads braces in a
// `#[case]` string as format arguments.
const STYLE_ONLOAD: &str = "<style onload=\"alert(1)\">.a{fill:red}</style>";

const STYLE_ONLOAD_SANITIZED: &str = "<style>.a{fill:red}</style>";

const STYLE_DARK_MODE: &str = "<style>@media (prefers-color-scheme: dark){.i{fill:#fff}}</style>";

const STYLE_CDATA_CSS: &str = "<style><![CDATA[.a > b{fill:red}]]></style>";

/// `provideSanitizedBodies()`.
#[rstest]
#[case::onload(
    "<rect onload=\"alert(1)\" fill=\"red\"/>",
    "<rect fill=\"red\"></rect>"
)]
#[case::onclick("<path onclick=\"x\" d=\"M0 0\"/>", "<path d=\"M0 0\"></path>")]
#[case::onerror("<image onerror=\"x\" href=\"#a\"/>", "<image href=\"#a\"></image>")]
#[case::onmouseover_nested(
    "<g onmouseover=\"x\"><path d=\"z\"/></g>",
    "<g><path d=\"z\"></path></g>"
)]
#[case::onfocusin("<rect onfocusin=\"x\"/>", "<rect></rect>")]
#[case::ontoggle("<rect ontoggle=\"x\"/>", "<rect></rect>")]
#[case::uppercase_ONLOAD("<rect ONLOAD=\"x\"/>", "<rect></rect>")]
#[case::mixed_case_OnLoad("<rect OnLoad=\"x\" d=\"m\"/>", "<rect d=\"m\"></rect>")]
#[case::script("<script>alert(1)</script><path d=\"y\"/>", "<path d=\"y\"></path>")]
#[case::self_closing_script("<script src=\"x.js\"/><path d=\"y\"/>", "<path d=\"y\"></path>")]
#[case::nested_script(
    "<g><defs><script>x</script></defs><path d=\"z\"/></g>",
    "<g><defs></defs><path d=\"z\"></path></g>"
)]
#[case::script_with_xlink_href(
    "<script xlink:href=\"https://evil/x.js\"/><path d=\"y\"/>",
    "<path d=\"y\"></path>"
)]
#[case::foreignObject(
    "<foreignObject><div onclick=\"x\">hi</div></foreignObject><path d=\"a\"/>",
    "<path d=\"a\"></path>"
)]
#[case::iframe(
    "<iframe src=\"javascript:alert(1)\"></iframe><path d=\"b\"/>",
    "<path d=\"b\"></path>"
)]
#[case::object("<object data=\"x\"></object><path d=\"b\"/>", "<path d=\"b\"></path>")]
#[case::embed("<embed src=\"x\"/><path d=\"b\"/>", "<path d=\"b\"></path>")]
#[case::handler("<handler>x</handler><path d=\"b\"/>", "<path d=\"b\"></path>")]
#[case::smil_set_onload(
    "<set attributeName=\"onload\" to=\"x\"/><path d=\"c\"/>",
    "<path d=\"c\"></path>"
)]
#[case::smil_animate_onclick(
    "<animate attributeName=\"onclick\" to=\"x\"/><path d=\"d\"/>",
    "<path d=\"d\"></path>"
)]
#[case::smil_animateTransform_onbegin(
    "<animateTransform attributeName=\"onbegin\" to=\"x\"/><path d=\"d\"/>",
    "<path d=\"d\"></path>"
)]
#[case::href_javascript("<a href=\"javascript:alert(1)\"/>", "<a></a>")]
#[case::xlink_href_javascript(
    "<a xlink:href=\"javascript:alert(1)\"><path d=\"e\"/></a>",
    "<a><path d=\"e\"></path></a>"
)]
#[case::href_javascript_with_spaces(
    "<a xlink:href=\"  javascript:alert(1)\"><path d=\"f\"/></a>",
    "<a><path d=\"f\"></path></a>"
)]
#[case::href_JaVaScRiPt_case("<a xlink:href=\"JaVaScRiPt:alert(1)\"/>", "<a></a>")]
#[case::href_javascript_with_control_chars("<a xlink:href=\"java\tscript:alert(1)\"/>", "<a></a>")]
#[case::href_data_text_html("<use href=\"data:text/html,xxx\"/>", "<use></use>")]
#[case::href_vbscript("<a href=\"vbscript:msgbox(1)\"/>", "<a></a>")]
#[case::href_data_image_svg_xml("<a href=\"data:image/svg+xml;base64,PHN2Zy8+\"/>", "<a></a>")]
#[case::href_unknown_scheme("<a href=\"weird:payload\"/>", "<a></a>")]
#[case::smil_animate_href(
    "<a><animate attributeName=\"href\" to=\"javascript:alert(1)\"/><path d=\"z\"/></a>",
    "<a><path d=\"z\"></path></a>"
)]
#[case::smil_set_xlink_href(
    "<a><set attributeName=\"xlink:href\" to=\"javascript:alert(1)\"/></a>",
    "<a></a>"
)]
#[case::cdata_mutation_re_serialized(
    "<g onclick=\"x\"><![CDATA[<img src=x onerror=alert(1)>]]></g>",
    "<g></g>"
)]
#[case::cdata_standalone("<g><![CDATA[<svg onload=alert(1)>]]></g>", "<g></g>")]
#[case::cdata_breaks_out_of_parent(
    "<g><![CDATA[</g><img src=x onerror=alert(1)>]]></g>",
    "<g></g>"
)]
#[case::processing_instruction("<g><?foo bar?></g>", "<g></g>")]
#[case::style_onload_attribute(STYLE_ONLOAD, STYLE_ONLOAD_SANITIZED)]
#[case::style_breakout_via_cdata(
    "<style><![CDATA[x{}</style><img src=x onerror=alert(1)>]]></style><path d=\"ok\"/>",
    "<path d=\"ok\"></path>"
)]
fn testFromBodySanitizes(#[case] body: &str, #[case] expected: &str) {
    let icon = IconFactory::new().from_body(body, PhpArray::new()).unwrap();

    assert_eq!(expected, icon.inner_svg());
}

/// `provideSafeBodies()`.
#[rstest]
#[case::path("<path d=\"M0 0h24v24H0z\" fill=\"none\"/>")]
#[case::group_circle("<g><circle cx=\"12\" cy=\"12\" r=\"10\"/></g>")]
#[case::gradient("<linearGradient id=\"a\"><stop offset=\"0\"/></linearGradient>")]
#[case::clipPath("<clipPath id=\"c\"><rect width=\"1\" height=\"1\"/></clipPath>")]
#[case::use_fragment("<use href=\"#a\"/>")]
#[case::anchor_https("<a href=\"https://example.com\"><path d=\"x\"/></a>")]
#[case::image_data_image("<image href=\"data:image/png;base64,AAAA\"/>")]
#[case::animate_opacity("<animate attributeName=\"opacity\" values=\"0;1\"/>")]
#[case::anchor_mailto("<a href=\"mailto:a@b.com\"><path d=\"x\"/></a>")]
#[case::anchor_tel("<a href=\"tel:+33123\"><path d=\"x\"/></a>")]
#[case::use_sprite_fragment("<use xlink:href=\"#icon-a\"/>")]
#[case::use_sprite_external("<use href=\"sprite.svg#icon-a\"/>")]
#[case::style_dark_mode(STYLE_DARK_MODE)]
#[case::style_cdata_css(STYLE_CDATA_CSS)]
fn testFromBodyKeepsSafeContentVerbatim(#[case] body: &str) {
    assert_eq!(
        body,
        IconFactory::new()
            .from_body(body, PhpArray::new())
            .unwrap()
            .inner_svg()
    );
}

/// `provideInvalidBodies()`.
#[rstest]
#[case::unclosed_tag("<path d=\"M0 0\"")]
#[case::mismatched_tags("<g><path d=\"z\"></g>")]
#[case::stray_ampersand("<path d=\"a & b\"/>")]
fn testFromBodyThrowsOnInvalidSvg(#[case] body: &str) {
    let error = IconFactory::new()
        .from_body(body, PhpArray::new())
        .unwrap_err();

    assert!(error.is_runtime());
}

#[rstest]
fn testFromBodyKeepsGivenAttributes() {
    let attributes = [
        ("viewBox", "0 0 16 16"),
        ("xmlns", "http://www.w3.org/2000/svg"),
    ];
    let icon = IconFactory::new()
        .from_body("<rect onload=\"alert(1)\"/>", strings(&attributes))
        .unwrap();

    assert_eq!("<rect></rect>", icon.inner_svg());
    assert_eq!(pairs(&strings(&attributes)), pairs(icon.attributes()));
}

#[rstest]
fn testFromFileSanitizesMaliciousIcon() {
    let icon = IconFactory::new()
        .from_file(&fixture("svg/malicious.svg"))
        .unwrap();

    assert_eq!(
        "<rect fill=\"red\"></rect><a><path d=\"M0 0\"></path></a><circle cx=\"1\" cy=\"1\" r=\"1\"></circle>",
        icon.inner_svg()
    );
    assert_eq!(
        pairs(&strings(&[
            ("xmlns", "http://www.w3.org/2000/svg"),
            ("xmlns:xlink", "http://www.w3.org/1999/xlink"),
            ("viewBox", "0 0 24 24"),
        ])),
        pairs(icon.attributes())
    );
}

/// `provideValidFiles()`.
#[rstest]
#[case::valid1("valid1", PATH.to_owned())]
#[case::valid5_nested_group_xml_prolog("valid5", format!("{PATH}<g>{PATH}</g>"))]
fn testFromFileReadsValidSvg(#[case] name: &str, #[case] expected_content: String) {
    let icon = IconFactory::new()
        .from_file(&fixture(&format!("svg/{name}.svg")))
        .unwrap();

    assert_eq!(expected_content, icon.inner_svg());
    assert_eq!(pairs(&strings(&ATTRIBUTES)), pairs(icon.attributes()));
}

/// `provideInvalidFiles()`.
#[rstest]
#[case::empty_file("invalid1")]
#[case::two_root_svgs("invalid2")]
#[case::wrapped_svgs("invalid3")]
#[case::empty_svg("invalid4")]
fn testFromFileThrowsOnInvalidSvg(#[case] name: &str) {
    let error = IconFactory::new()
        .from_file(&fixture(&format!("svg/{name}.svg")))
        .unwrap_err();

    assert!(error.is_runtime());
}
