//! Port of tests/Twig/ImageRuntimeTest.php.
//!
//! Upstream: symfony/ux-image tests/Twig/ImageRuntimeTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a test case keeps its kernel and the one-at-a-time lock until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::{PhpArray, php_array};
use symfony_ux_image::twig::image_extension::ImageExtension;
use symfony_ux_image::twig::image_runtime::ImageRuntime;

use crate::kernel_case::{Case, previous_invalid_argument};

const CLASS: &str = "Symfony\\UX\\Image\\Tests\\Twig\\ImageRuntimeTest";

/// `renderPictureFunction($src, $alt, $options, $attributes)`.
fn render_picture_function(
    src: &str,
    alt: &str,
    options: PhpArray,
    attributes: PhpArray,
) -> Result<String, twig::Error> {
    let case = Case::booted(CLASS, "test");
    case.render(
        "{{ ux_picture(src, alt, options, attributes) }}",
        php_array![
            "src" => src,
            "alt" => alt,
            "options" => options,
            "attributes" => attributes,
        ],
    )
    .map(|html| html.trim().to_owned())
}

/// `renderUrlFunction($src, $options)`.
fn render_url_function(src: &str, options: PhpArray) -> Result<String, twig::Error> {
    let case = Case::booted(CLASS, "test");
    case.render(
        "{{ ux_image_url(src, options) }}",
        php_array!["src" => src, "options" => options],
    )
}

/// `renderFunction($src, $alt, $options, $autoFormat, $attributes)`.
fn render_function(
    src: &str,
    alt: &str,
    options: PhpArray,
    auto_format: bool,
    attributes: PhpArray,
) -> Result<String, twig::Error> {
    let case = Case::booted(
        CLASS,
        if auto_format {
            "test"
        } else {
            "no_auto_format"
        },
    );
    case.render(
        "{{ ux_image(src, alt, options, attributes) }}",
        php_array![
            "src" => src,
            "alt" => alt,
            "options" => options,
            "attributes" => attributes,
        ],
    )
    .map(|html| html.trim().to_owned())
}

#[test]
fn testTheExtensionAndRuntimeAreRegistered() {
    let case = Case::booted(CLASS, "test");
    let twig = case.twig().environment().unwrap();

    assert!(twig.has_extension(ImageExtension::CLASS));
    assert!(twig.runtime_of::<ImageRuntime>(ImageRuntime::CLASS).is_ok());
}

#[test]
fn testItDoesNotRegisterAGlobalHtmlAttrTypeFilter() {
    // The layout style is built as an InlineStyle in PHP, so we don't need to publish twig/html-extra's filter into every app.
    let case = Case::booted(CLASS, "test");
    let twig = case.twig().environment().unwrap();

    assert!(
        !twig
            .filter_names()
            .iter()
            .any(|name| name.as_slice() == b"html_attr_type")
    );
}

#[test]
fn testItRendersASingleImgForAnAutoFormatProvider() {
    let html = render_function(
        "/hero.jpg",
        "Hero",
        php_array!["width" => 800, "height" => 450],
        true,
        PhpArray::new(),
    )
    .unwrap();

    assert!(html.starts_with("<img "), "{html}");
    assert!(html.contains("alt=\"Hero\""), "{html}");
    assert!(html.contains("aspect-ratio: 800 / 450"), "{html}");
}

#[test]
fn testUxImageRendersAnImgEvenWhenTheProviderDoesNotNegotiateTheFormat() {
    let html = render_function(
        "/hero.jpg",
        "",
        php_array!["width" => 800],
        false,
        PhpArray::new(),
    )
    .unwrap();

    assert!(html.starts_with("<img "), "{html}");
    assert!(!html.contains("<picture>"), "{html}");
}

#[test]
fn testUxPictureRendersAPictureEvenWhenTheProviderNegotiatesTheFormat() {
    let html = render_picture_function(
        "/hero.jpg",
        "Hero",
        php_array!["width" => 800],
        php_array!["class" => "rounded"],
    )
    .unwrap();

    assert!(
        html.starts_with("<picture><source type=\"image/avif\""),
        "{html}"
    );
    assert!(html.contains("<source type=\"image/webp\""), "{html}");
    assert!(html.contains("alt=\"Hero\""), "{html}");
    assert!(html.contains("class=\"rounded\""), "{html}");
    assert!(html.ends_with("</picture>"), "{html}");
}

#[test]
fn testAnExplicitFormatOptionIsAccepted() {
    let html = render_function(
        "/hero.jpg",
        "",
        php_array!["width" => 800, "format" => "webp"],
        false,
        PhpArray::new(),
    )
    .unwrap();

    assert!(html.starts_with("<img "), "{html}");
    assert!(html.contains("fm=webp"), "{html}");
}

#[test]
fn testAnUnknownOptionFailsClearlyInsteadOfARawPhpError() {
    let error = render_function(
        "/hero.jpg",
        "",
        php_array!["width" => 800, "class" => "rounded"],
        true,
        PhpArray::new(),
    )
    .unwrap_err();

    let message = previous_invalid_argument(&error);
    assert!(
        message.starts_with("Unknown image option \"class\": expected one of \"layout\""),
        "{message}"
    );
}

#[test]
fn testAnInvalidLayoutFailsClearly() {
    let error = render_function(
        "/hero.jpg",
        "",
        php_array!["layout" => "not-a-layout"],
        true,
        PhpArray::new(),
    )
    .unwrap_err();

    assert_eq!(
        "Invalid \"layout\" value \"not-a-layout\": expected one of \"fixed\", \"constrained\", \"full-width\".",
        previous_invalid_argument(&error)
    );
}

#[test]
fn testCallerAttributesAreRendered() {
    let html = render_function(
        "/hero.jpg",
        "",
        php_array!["width" => 800],
        true,
        php_array!["class" => "rounded", "data-test" => "1"],
    )
    .unwrap();

    assert!(html.contains("class=\"rounded\""), "{html}");
    assert!(html.contains("data-test=\"1\""), "{html}");
}

#[test]
fn testACallerAttributeWinsOverTheGeneratedDefault() {
    let html = render_function(
        "/hero.jpg",
        "",
        php_array!["width" => 800],
        true,
        php_array!["loading" => "eager"],
    )
    .unwrap();

    assert!(html.contains("loading=\"eager\""), "{html}");
    assert!(!html.contains("loading=\"lazy\""), "{html}");
}

#[test]
fn testACallerStyleMergesIntoTheLayoutStyle() {
    let html = render_function(
        "/hero.jpg",
        "",
        php_array!["width" => 800, "height" => 450],
        true,
        php_array!["style" => php_array!["border-radius" => "8px"]],
    )
    .unwrap();

    assert!(html.contains("aspect-ratio: 800 / 450"), "{html}");
    assert!(html.contains("border-radius: 8px"), "{html}");
}

#[test]
fn testACallerStringStyleMergesIntoTheLayoutStyle() {
    let html = render_function(
        "/hero.jpg",
        "",
        php_array!["width" => 800, "height" => 450],
        true,
        php_array!["style" => "border-radius: 8px"],
    )
    .unwrap();

    assert!(html.contains("aspect-ratio: 800 / 450"), "{html}");
    assert!(html.contains("border-radius: 8px"), "{html}");
}

#[test]
fn testACallerSizesOverridesEverySourceAndTheImgInThePictureBranch() {
    let html = render_picture_function(
        "/hero.jpg",
        "",
        php_array!["width" => 800],
        php_array!["sizes" => "50vw"],
    )
    .unwrap();

    assert_eq!(4, html.matches("sizes=\"50vw\"").count(), "{html}");
    assert!(!html.contains("100vw"), "{html}");
}

#[test]
fn testUxImageUrlRendersOneEscapedUrl() {
    let url = render_url_function("og.jpg", php_array!["width" => 1200, "height" => 630]).unwrap();

    assert_eq!("/og.jpg?w=1200&amp;fm=&amp;h=630&amp;fit=cover", url);
}

#[test]
fn testUxImageUrlTakesAFitByName() {
    let url = render_url_function(
        "og.jpg",
        php_array!["width" => 400, "height" => 400, "fit" => "contain"],
    )
    .unwrap();

    assert!(url.contains("fit=contain"), "{url}");
}

#[test]
fn testUxImageUrlRejectsAnOptionItDoesNotKnow() {
    let error = render_url_function("og.jpg", php_array!["layout" => "fixed"]).unwrap_err();

    assert_eq!(
        "Unknown image URL option \"layout\": expected one of \"width\", \"height\", \"fit\", \"format\", \"quality\", \"operations\", \"preset\".",
        previous_invalid_argument(&error)
    );
}

#[test]
fn testAnOperationsKeyNamingNoInstalledProviderIsRejected() {
    let error = render_url_function(
        "og.jpg",
        php_array!["operations" => php_array!["cloudfare" => php_array!["gravity" => "auto"]]],
    )
    .unwrap_err();

    assert_eq!(
        "The \"operations\" option has a \"cloudfare\" key, which is not an installed image provider (installed: \"fake\", \"null\").",
        previous_invalid_argument(&error)
    );
}

#[test]
fn testTheRendererAlsoRejectsAnOperationsKeyNamingNoInstalledProvider() {
    let error = render_function(
        "/hero.jpg",
        "Hero",
        php_array![
            "width" => 400,
            "operations" => php_array!["cloudfare" => php_array!["gravity" => "auto"]],
        ],
        true,
        PhpArray::new(),
    )
    .unwrap_err();

    let message = previous_invalid_argument(&error);
    assert!(
        message.starts_with("The \"operations\" option has a \"cloudfare\" key"),
        "{message}"
    );
}

#[test]
fn testUxImageUrlAppliesAPreset() {
    let url = render_url_function(
        "og.jpg",
        php_array!["preset" => "thumbnail", "width" => 300],
    )
    .unwrap();

    assert_eq!(
        "/og.jpg?w=300&amp;fm=&amp;h=200&amp;fit=cover&amp;q=70&amp;sharpen=2",
        url
    );
}

#[test]
fn testUxImageUrlRejectsAnUnknownPreset() {
    let error = render_url_function("og.jpg", php_array!["preset" => "thumbnial"]).unwrap_err();

    assert_eq!(
        "The image preset \"thumbnial\" does not exist (defined: \"thumbnail\", \"banner\").",
        previous_invalid_argument(&error)
    );
}

#[test]
fn testUxImageAppliesAPreset() {
    let html = render_function(
        "/hero.jpg",
        "Hero",
        php_array!["preset" => "thumbnail"],
        true,
        PhpArray::new(),
    )
    .unwrap();

    assert!(html.contains("width=\"200\""), "{html}");
    assert!(html.contains("height=\"200\""), "{html}");
    assert!(html.contains("q=70&amp;sharpen=2"), "{html}");
}

#[test]
fn testUxPictureAppliesAPreset() {
    let html = render_picture_function(
        "/hero.jpg",
        "Hero",
        php_array!["preset" => "thumbnail"],
        PhpArray::new(),
    )
    .unwrap();

    assert!(html.starts_with("<picture>"), "{html}");
    assert!(html.contains("q=70&amp;sharpen=2"), "{html}");
}

#[test]
fn testAPresetProvidesTheHeightAFullWidthLayoutNeeds() {
    let html = render_function(
        "/hero.jpg",
        "Hero",
        php_array!["layout" => "full-width", "preset" => "banner"],
        true,
        PhpArray::new(),
    )
    .unwrap();

    assert!(html.contains("height=\"450\""), "{html}");
}
