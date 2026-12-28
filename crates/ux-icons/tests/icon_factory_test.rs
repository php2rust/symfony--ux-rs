//! tests/Unit/IconFactoryTest.php: names and assertions are PHPUnit's; the
//! data providers' cases are `#[case]`s.
//!
//! Upstream: symfony/ux-icons tests/Unit/IconFactoryTest.php

use std::io::Write;

use php_value::PhpArray;
use rstest::rstest;
use symfony_ux_icons::icon::Icon;
use symfony_ux_icons::icon_factory::IconFactory;
use tempfile::NamedTempFile;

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
#[case::data_controller(
    "<g data-controller=\"live\" data-live-url-value=\"https://example.com/\" data-poll=\"$render\"/>",
    "<g></g>"
)]
#[case::data_action_nested(
    "<g><path data-action=\"mousemove@window->live#action\" data-live-action-param=\"save\" d=\"z\"/></g>",
    "<g><path d=\"z\"></path></g>"
)]
#[case::mixed_case_Data_Controller(
    "<rect Data-Controller=\"live\" d=\"m\"/>",
    "<rect d=\"m\"></rect>"
)]
#[case::prefixed_data_controller(
    "<path xmlns:x=\"urn:x\" x:data-controller=\"live\" d=\"M0 0\"/>",
    "<path xmlns:x=\"urn:x\" d=\"M0 0\"></path>"
)]
#[case::data_name_made_with_a_prefix(
    "<path xmlns:data-x=\"urn:x\" data-x:y=\"1\" d=\"M0 0\"/>",
    "<path d=\"M0 0\"></path>"
)]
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
#[case::script_inside_style(
    "<style><script>alert(1)</script></style><path d=\"ok\"/>",
    "<style></style><path d=\"ok\"></path>"
)]
#[case::event_handler_inside_style(
    "<style><image href=\"#a\" onerror=\"alert(1)\"/></style>",
    "<style><image href=\"#a\"></image></style>"
)]
#[case::xhtml_style(
    "<style xmlns=\"http://www.w3.org/1999/xhtml\">&lt;img src=x onerror=alert(1)&gt;</style><path d=\"ok\"/>",
    "<path d=\"ok\"></path>"
)]
#[case::xhtml_style_with_cdata(
    "<style xmlns=\"http://www.w3.org/1999/xhtml\"><![CDATA[<img src=x onerror=alert(1)>]]></style><path d=\"ok\"/>",
    "<path d=\"ok\"></path>"
)]
#[case::xhtml_xmp(
    "<xmp xmlns=\"http://www.w3.org/1999/xhtml\">&lt;img src=x onerror=alert(1)&gt;</xmp><path d=\"ok\"/>",
    "<path d=\"ok\"></path>"
)]
#[case::nested_xhtml_element(
    "<g><noembed xmlns=\"http://www.w3.org/1999/xhtml\">&lt;img src=x onerror=alert(1)&gt;</noembed></g>",
    "<g></g>"
)]
#[case::foreign_namespace_element(
    "<i:pgf xmlns:i=\"urn:x\">data</i:pgf><path d=\"ok\"/>",
    "<path d=\"ok\"></path>"
)]
#[case::html_breakout_tag("<p>x</p><path d=\"ok\"/>", "<path d=\"ok\"></path>")]
#[case::nested_html_breakout_tag("<g><IMG src=\"x\"/></g>", "<g></g>")]
#[case::meta_refresh(
    "<meta http-equiv=\"refresh\" content=\"0;url=https://example.com/\"/><path d=\"ok\"/>",
    "<path d=\"ok\"></path>"
)]
#[case::font(
    "<font color=\"red\">x</font><path d=\"ok\"/>",
    "<path d=\"ok\"></path>"
)]
#[case::frame(
    "<frame src=\"javascript:alert(1)\"><g id=\"a\"/></frame><path d=\"ok\"/>",
    "<path d=\"ok\"></path>"
)]
#[case::uppercase_FRAME("<g><FRAME src=\"javascript:alert(1)\"/></g>", "<g></g>")]
#[case::base(
    "<base href=\"https://example.com/\"/><path d=\"ok\"/>",
    "<path d=\"ok\"></path>"
)]
#[case::form(
    "<form action=\"https://example.com/\"><path d=\"x\"/></form><path d=\"ok\"/>",
    "<path d=\"ok\"></path>"
)]
#[case::custom_element(
    "<turbo-frame id=\"a\" src=\"https://example.com/\"/><path d=\"ok\"/>",
    "<path d=\"ok\"></path>"
)]
#[case::noscript("<noscript></noscript><path d=\"ok\"/>", "<path d=\"ok\"></path>")]
#[case::textarea("<textarea></textarea><path d=\"ok\"/>", "<path d=\"ok\"></path>")]
#[case::local_name_with_a_prefix(
    "<g xmlns:s=\"http://www.w3.org/2000/svg\" xmlns:h=\"http://www.w3.org/1999/xhtml\"><s:h:iframe src=\"javascript:alert(1)\"/></g>",
    "<g xmlns:s=\"http://www.w3.org/2000/svg\" xmlns:h=\"http://www.w3.org/1999/xhtml\"></g>"
)]
#[case::xhtml_default_namespace(
    "<g xmlns:s=\"http://www.w3.org/2000/svg\"><s:g xmlns=\"http://www.w3.org/1999/xhtml\"><s:a href=\"https://example.com/\"><s:path d=\"ok\"/></s:a></s:g></g>",
    "<g xmlns:s=\"http://www.w3.org/2000/svg\"><g><a href=\"https://example.com/\"><path d=\"ok\"></path></a></g></g>"
)]
#[case::element_in_title(
    "<title>Home<base href=\"https://example.com/\"/></title><path d=\"ok\"/>",
    "<title>Home</title><path d=\"ok\"></path>"
)]
#[case::element_in_desc("<desc>Home<style>x</style></desc>", "<desc>Home</desc>")]
#[case::comment_ended_early(
    "<!--><img src=x onerror=alert(1)>--><path d=\"ok\"/>",
    "<path d=\"ok\"></path>"
)]
#[case::comment_ended_early_with_a_dash(
    "<!---><img src=x onerror=alert(1)>--><path d=\"ok\"/>",
    "<path d=\"ok\"></path>"
)]
#[case::nested_comment("<g><!-- x --></g>", "<g></g>")]
#[case::style_cdata_with_markup(
    "<style><![CDATA[</noscript><img src=x onerror=alert(1)>]]></style>",
    "<style>&lt;/noscript&gt;&lt;img src=x onerror=alert(1)&gt;</style>"
)]
#[case::attribute_value_with_markup(
    "<path d=\"ok\" aria-label=\"&lt;/noscript&gt;&lt;img src=x onerror=alert(1)&gt;\"/>",
    "<path d=\"ok\"></path>"
)]
#[case::smil_attributeName_in_another_case(
    "<a><set ATTRIBUTENAME=\"href\" to=\"javascript:alert(1)\"/><path d=\"z\"/></a>",
    "<a><path d=\"z\"></path></a>"
)]
#[case::smil_attributeName_with_a_prefix_in_its_value(
    "<a><set attributeName=\"q:href\" to=\"javascript:alert(1)\"/><path d=\"z\"/></a>",
    "<a><path d=\"z\"></path></a>"
)]
#[case::xlink_href_under_another_prefix(
    "<a xmlns:q=\"http://www.w3.org/1999/xlink\" q:href=\"javascript:alert(1)\"><path d=\"z\"/></a>",
    "<a xmlns:q=\"http://www.w3.org/1999/xlink\"><path d=\"z\"></path></a>"
)]
#[case::prefixed_event_handler(
    "<path xmlns:x=\"urn:x\" x:onclick=\"alert(1)\" d=\"M0 0\"/>",
    "<path xmlns:x=\"urn:x\" d=\"M0 0\"></path>"
)]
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
#[case::filter(
    "<filter id=\"f\"><feGaussianBlur stdDeviation=\"1\"/><feOffset dx=\"1\"/></filter>"
)]
#[case::mask("<mask id=\"m\"><rect width=\"1\" height=\"1\" fill=\"#fff\"/></mask>")]
#[case::text("<text x=\"0\" y=\"10\">A<tspan>B</tspan></text>")]
#[case::symbol("<defs><symbol id=\"s\"><path d=\"M0 0\"/></symbol></defs><use href=\"#s\"/>")]
#[case::animateTransform(
    "<animateTransform attributeName=\"transform\" type=\"rotate\" from=\"0\" to=\"360\" dur=\"1s\"/>"
)]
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
#[case::NUL_byte_after_the_end_of_the_svg("<path d=\"M0 0\"/></svg>\0<img src=x onerror=alert(1)>")]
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

/// The icon of a temporary file with this content.
fn icon_of(content: &str) -> Icon {
    let mut file = NamedTempFile::with_prefix("ux_icon_").unwrap();
    file.write_all(content.as_bytes()).unwrap();
    IconFactory::new().from_file(file.path()).unwrap()
}

/// The attributes that remain on the `<svg>` of the two tests below.
fn root_attributes() -> PhpArray {
    strings(&[
        ("xmlns", "http://www.w3.org/2000/svg"),
        ("xmlns:x", "urn:x"),
        ("viewBox", "0 0 24 24"),
    ])
}

#[rstest]
fn testFromFileSanitizesPrefixedAttributesOfTheRootElement() {
    let icon = icon_of(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:x="urn:x" x:onload="alert(1)" viewBox="0 0 24 24"><path d="M0 0"/></svg>"#,
    );

    assert_eq!(&root_attributes(), icon.attributes());
}

#[rstest]
fn testFromFileSanitizesDataAttributesOfTheRootElement() {
    let icon = icon_of(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:x="urn:x" data-controller="live" x:data-live-url-value="https://example.com/" viewBox="0 0 24 24"><path d="M0 0"/></svg>"#,
    );

    assert_eq!(&root_attributes(), icon.attributes());
}

/// `provideFilesWithEntityReferences()`: browsers read `&colon;` as `:`,
/// not as the empty string that the DTD of the file declares.
#[rstest]
#[case::href(
    "<a href=\"javascript&colon;alert(1)\"><path d=\"M0 0\"/></a>",
    "<a href=\"javascriptalert(1)\"><path d=\"M0 0\"></path></a>"
)]
#[case::href_with_the_scheme_in_an_entity(
    "<a href=\"javascript&c;alert(1)\"><path d=\"M0 0\"/></a>",
    "<a><path d=\"M0 0\"></path></a>"
)]
#[case::smil_attributeName(
    "<a><set attributeName=\"xlink&colon;href\" to=\"javascript:alert(1)\"/><path d=\"M0 0\"/></a>",
    "<a><set attributeName=\"xlinkhref\" to=\"javascript:alert(1)\"></set><path d=\"M0 0\"></path></a>"
)]
#[case::text("<text>&t;</text>", "<text></text>")]
fn testFromFileReplacesEntityReferences(#[case] content: &str, #[case] expected: &str) {
    let icon = icon_of(&format!(
        r#"<!DOCTYPE svg [<!ENTITY colon ""><!ENTITY c ":"><!ENTITY t "text">]><svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink">{content}</svg>"#
    ));

    assert_eq!(expected, icon.inner_svg());
}
