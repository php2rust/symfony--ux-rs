//! Upstream: symfony/ux-image tests/Renderer/LayoutResolverTest.php

use rstest::rstest;
use symfony_ux_image::Layout;
use symfony_ux_image::renderer::LayoutResolver;

fn style(entries: &[(&str, &str)]) -> Vec<(String, String)> {
    entries
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

fn get<'a>(style: &'a [(String, String)], name: &str) -> Option<&'a str> {
    style
        .iter()
        .find(|(property, _)| property == name)
        .map(|(_, value)| value.as_str())
}

#[test]
fn testFixedGivesOneAndTwoTimesTheWidth() {
    assert_eq!(
        LayoutResolver::default().breakpoints(Layout::Fixed, Some(400)),
        [400, 800]
    );
}

#[test]
fn testConstrainedAddsTheLadderEntriesBelowTwiceTheWidth() {
    assert_eq!(
        LayoutResolver::default().breakpoints(Layout::Constrained, Some(800)),
        [640, 750, 800, 828, 960, 1080, 1280, 1600]
    );
}

#[test]
fn testFullWidthGivesTheWholeLadderAscending() {
    let breakpoints = LayoutResolver::default().breakpoints(Layout::FullWidth, None);

    assert_eq!(
        (breakpoints.first(), breakpoints.last(), breakpoints.len()),
        (
            Some(&640),
            Some(&6016),
            LayoutResolver::DEFAULT_RESOLUTIONS.len()
        )
    );
}

#[test]
fn testFullWidthUsesTheInjectedResolutionsInsteadOfTheDefaultLadder() {
    assert_eq!(
        LayoutResolver::new(vec![1600, 800, 400]).breakpoints(Layout::FullWidth, None),
        [400, 800, 1600]
    );
}

#[test]
fn testConstrainedFiltersTheInjectedResolutions() {
    assert_eq!(
        LayoutResolver::new(vec![1600, 800, 500, 400]).breakpoints(Layout::Constrained, Some(500)),
        [400, 500, 800, 1000]
    );
}

#[test]
fn testFixedIgnoresTheInjectedResolutions() {
    assert_eq!(
        LayoutResolver::new(vec![1600, 1200]).breakpoints(Layout::Fixed, Some(400)),
        [400, 800]
    );
}

#[test]
fn testConstrainedWithoutAWidthGivesNothing() {
    assert_eq!(
        LayoutResolver::default().breakpoints(Layout::Constrained, None),
        Vec::<i64>::new()
    );
}

#[rstest]
#[case::fixed(Layout::Fixed, Some(400), Some("400px"))]
#[case::constrained(
    Layout::Constrained,
    Some(800),
    Some("(min-width: 800px) 800px, 100vw")
)]
#[case::full_width(Layout::FullWidth, None, Some("100vw"))]
#[case::constrained_without_width(Layout::Constrained, None, None)]
fn testSizes(#[case] layout: Layout, #[case] width: Option<i64>, #[case] expected: Option<&str>) {
    assert_eq!(
        LayoutResolver::default().sizes(layout, width).as_deref(),
        expected
    );
}

#[test]
fn testFixedStyle() {
    assert_eq!(
        LayoutResolver::default().style(Layout::Fixed, Some(120), Some(40), "cover"),
        style(&[
            ("object-fit", "cover"),
            ("width", "120px"),
            ("height", "40px")
        ])
    );
}

#[test]
fn testConstrainedStyle() {
    assert_eq!(
        LayoutResolver::default().style(Layout::Constrained, Some(800), Some(450), "cover"),
        style(&[
            ("object-fit", "cover"),
            ("max-width", "800px"),
            ("max-height", "450px"),
            ("aspect-ratio", "800 / 450"),
            ("width", "100%"),
            ("height", "auto"),
        ])
    );
}

#[test]
fn testFullWidthStyleWithADerivableRatioEmitsTheRatioAndAnAutoHeight() {
    assert_eq!(
        LayoutResolver::default().style(Layout::FullWidth, Some(800), Some(450), "cover"),
        style(&[
            ("object-fit", "cover"),
            ("width", "100%"),
            ("aspect-ratio", "800 / 450"),
            ("height", "auto"),
        ])
    );
}

#[test]
fn testFullWidthStyleWithOnlyAHeightEmitsTheHeightAndNoRatio() {
    assert_eq!(
        LayoutResolver::default().style(Layout::FullWidth, None, Some(450), "cover"),
        style(&[
            ("object-fit", "cover"),
            ("width", "100%"),
            ("height", "450px")
        ])
    );
}

#[test]
fn testStyleOmitsAspectRatioWhenADimensionIsMissing() {
    let style = LayoutResolver::default().style(Layout::Constrained, Some(800), None, "cover");

    assert_eq!(get(&style, "aspect-ratio"), None);
}

#[rstest]
#[case::constrained(Layout::Constrained)]
#[case::full_width(Layout::FullWidth)]
fn testAnyStyleWithAnAspectRatioAlsoDeclaresAnAutoHeight(#[case] layout: Layout) {
    let style = LayoutResolver::default().style(layout, Some(800), Some(450), "cover");

    assert_eq!(
        (get(&style, "aspect-ratio").is_some(), get(&style, "height")),
        (true, Some("auto"))
    );
}

#[test]
fn testObjectFitIsOverridable() {
    let style = LayoutResolver::default().style(Layout::Fixed, Some(120), Some(40), "contain");

    assert_eq!(get(&style, "object-fit"), Some("contain"));
}
