//! Port of tests/Twig/ImageComponentTest.php.
//!
//! Upstream: symfony/ux-image tests/Twig/ImageComponentTest.php

use php_value::{PhpArray, php_array};

use crate::kernel_case::{Case, previous_invalid_argument};

const CLASS: &str = "Symfony\\UX\\Image\\Tests\\Twig\\ImageComponentTest";

/// `renderComponent($props, $autoFormat, $component)`.
fn render_component(
    props: PhpArray,
    auto_format: bool,
    component: &str,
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
        "{{ component(name, props) }}",
        php_array!["name" => component, "props" => props],
    )
    .map(|html| html.trim().to_owned())
}

#[test]
fn testItRendersASingleImgForAnAutoFormatProvider() {
    let html = render_component(
        php_array!["src" => "/hero.jpg", "alt" => "Hero", "width" => 800, "height" => 450],
        true,
        "ux:image",
    )
    .unwrap();

    assert!(html.starts_with("<img "), "{html}");
    assert!(html.contains("alt=\"Hero\""), "{html}");
    assert!(html.contains("aspect-ratio: 800 / 450"), "{html}");
}

#[test]
fn testItRendersAnImgEvenWhenTheProviderDoesNotNegotiateTheFormat() {
    let html = render_component(
        php_array!["src" => "/hero.jpg", "alt" => "", "width" => 800],
        false,
        "ux:image",
    )
    .unwrap();

    assert!(html.starts_with("<img "), "{html}");
    assert!(!html.contains("<picture>"), "{html}");
}

#[test]
fn testThePictureComponentRendersAPictureEvenWhenTheProviderNegotiatesTheFormat() {
    let html = render_component(
        php_array!["src" => "/hero.jpg", "alt" => "", "width" => 800],
        true,
        "ux:picture",
    )
    .unwrap();

    assert!(html.starts_with("<picture>"), "{html}");
    assert!(html.contains("<source type=\"image/avif\""), "{html}");
    assert!(html.contains("<source type=\"image/webp\""), "{html}");
    assert!(html.contains("<source type=\"image/jpeg\""), "{html}");
    assert!(html.ends_with("</picture>"), "{html}");
}

#[test]
fn testAnExplicitFormatPropRendersASingleImgInsteadOfAPicture() {
    let html = render_component(
        php_array!["src" => "/hero.jpg", "alt" => "", "width" => 800, "format" => "webp"],
        false,
        "ux:image",
    )
    .unwrap();

    assert!(html.starts_with("<img "), "{html}");
    assert!(!html.contains("<source"), "{html}");
    assert!(!html.contains("format=\"webp\""), "{html}");
    assert!(html.contains("fm=webp"), "{html}");
}

#[test]
fn testCallerAttributesAreRendered() {
    let html = render_component(
        php_array![
            "src" => "/hero.jpg",
            "alt" => "",
            "width" => 800,
            "class" => "rounded",
            "data-test" => "1",
        ],
        true,
        "ux:image",
    )
    .unwrap();

    assert!(html.contains("class=\"rounded\""), "{html}");
    assert!(html.contains("data-test=\"1\""), "{html}");
}

#[test]
fn testACallerStyleMergesIntoTheLayoutStyle() {
    let html = render_component(
        php_array![
            "src" => "/hero.jpg",
            "alt" => "",
            "width" => 800,
            "height" => 450,
            "style" => php_array!["border-radius" => "8px"],
        ],
        true,
        "ux:image",
    )
    .unwrap();

    assert!(html.contains("aspect-ratio: 800 / 450"), "{html}");
    assert!(html.contains("border-radius: 8px"), "{html}");
}

#[test]
fn testACallerStringStyleMergesIntoTheLayoutStyle() {
    let html = render_component(
        php_array![
            "src" => "/hero.jpg",
            "alt" => "",
            "width" => 800,
            "height" => 450,
            "style" => "border-radius: 8px",
        ],
        true,
        "ux:image",
    )
    .unwrap();

    assert!(html.contains("aspect-ratio: 800 / 450"), "{html}");
    assert!(html.contains("border-radius: 8px"), "{html}");
}

#[test]
fn testACallerSizesOverridesEverySourceAndTheImgInThePictureBranch() {
    let html = render_component(
        php_array!["src" => "/hero.jpg", "alt" => "", "width" => 800, "sizes" => "50vw"],
        true,
        "ux:picture",
    )
    .unwrap();

    assert_eq!(4, html.matches("sizes=\"50vw\"").count(), "{html}");
    assert!(!html.contains("100vw"), "{html}");
}

#[test]
fn testAnInvalidLayoutFailsClearly() {
    let error = render_component(
        php_array!["src" => "/hero.jpg", "alt" => "", "width" => 800, "layout" => "not-a-layout"],
        true,
        "ux:image",
    )
    .unwrap_err();

    assert_eq!(
        "Invalid \"layout\" value \"not-a-layout\": expected one of \"fixed\", \"constrained\", \"full-width\".",
        previous_invalid_argument(&error)
    );
}

#[test]
fn testThePresetPropAppliesThePreset() {
    let html = render_component(
        php_array!["src" => "/hero.jpg", "alt" => "Hero", "preset" => "thumbnail"],
        true,
        "ux:image",
    )
    .unwrap();

    assert!(html.contains("width=\"200\""), "{html}");
    assert!(html.contains("q=70&amp;sharpen=2"), "{html}");
}

#[test]
fn testThePictureComponentAppliesThePreset() {
    let props = php_array!["src" => "/hero.jpg", "alt" => "Hero", "preset" => "thumbnail"];
    let html = render_component(props, true, "ux:picture").unwrap();

    assert!(html.starts_with("<picture>"), "{html}");
    assert!(html.contains("q=70&amp;sharpen=2"), "{html}");
}
