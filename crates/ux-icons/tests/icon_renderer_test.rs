//! tests/Unit/IconRendererTest.php: names and assertions are PHPUnit's;
//! the data providers' cases are `#[case]`s. The test that counts the
//! registry's `get()` calls with a mock counts them in
//! `InMemoryIconRegistry`.
//!
//! Upstream: symfony/ux-icons tests/Unit/IconRendererTest.php

use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_ux_icons::icon::Icon;
use symfony_ux_icons::icon_renderer::{IconRenderer, IconRendererOptions};
use symfony_ux_icons::icon_renderer_interface::IconRendererInterface;

use crate::util::{CountingRegistry, InMemoryIconRegistry};
use crate::{array, strings};

/// `createRegistry($icons)`: each icon as its inner SVG, with
/// attributes.
fn create_registry(icons: Vec<(&str, &str, PhpArray)>) -> InMemoryIconRegistry {
    InMemoryIconRegistry::new(
        icons
            .into_iter()
            .map(|(name, svg, attributes)| (name, Icon::new(svg, attributes)))
            .collect(),
    )
}

/// `createRegistry()` of icons without attributes.
fn plain(icons: &[(&str, &str)]) -> InMemoryIconRegistry {
    create_registry(
        icons
            .iter()
            .map(|(name, svg)| (*name, *svg, PhpArray::new()))
            .collect(),
    )
}

fn none() -> PhpArray {
    PhpArray::new()
}

/// An array of arrays.
fn nested(pairs: Vec<(&str, PhpArray)>) -> PhpArray {
    array(
        pairs
            .into_iter()
            .map(|(k, v)| (k, Value::Array(v)))
            .collect(),
    )
}

/// `new IconRenderer($registry, $defaultIconAttributes, $iconAliases,
/// $iconSetsAttributes, $iconSuffixAttributes)`.
fn renderer(
    registry: InMemoryIconRegistry,
    default_icon_attributes: PhpArray,
    icon_aliases: PhpArray,
    icon_sets_attributes: PhpArray,
    icon_suffix_attributes: PhpArray,
) -> IconRenderer {
    IconRenderer::new(
        Box::new(registry),
        IconRendererOptions {
            default_icon_attributes,
            icon_aliases,
            icon_sets_attributes,
            icon_suffix_attributes,
        },
    )
}

/// `str_replace(' aria-hidden="true"', '', $svg)`.
fn without_aria_hidden(svg: &str) -> String {
    svg.replace(" aria-hidden=\"true\"", "")
}

#[rstest]
fn testRenderIcon() {
    let registry = plain(&[("user", "<circle ")]);
    let icon_renderer = renderer(registry, none(), none(), none(), none());

    let icon = icon_renderer.render_icon("user", &none()).unwrap();

    assert!(icon.contains("<svg"));
    assert!(icon.contains("<circle"));
}

#[rstest]
fn testRenderIconThrowsExceptionWhenIconNotFound() {
    let registry = plain(&[]);
    let icon_renderer = renderer(registry, none(), none(), none(), none());

    let error = icon_renderer.render_icon("foo", &none()).unwrap_err();
    assert_eq!(
        "Symfony\\UX\\Icons\\Exception\\IconNotFoundException",
        error.class()
    );
}

#[rstest]
fn testRenderIconThrowsExceptionWhenAttributesAreInvalid() {
    let registry = plain(&[("foo", "<path d=\"M0 0L12 12\"/>")]);
    let icon_renderer = renderer(registry, none(), none(), none(), none());

    let attributes = PhpArray::list([Value::Int(1), Value::Int(2), Value::Null]);
    let error = icon_renderer.render_icon("foo", &attributes).unwrap_err();
    assert_eq!("InvalidArgumentException", error.class());
}

#[rstest]
fn testRenderIconWithAttributes() {
    let registry = plain(&[("foo", "<path d=\"M0 0L12 12\"/>")]);
    let icon_renderer = renderer(registry, none(), none(), none(), none());
    let attributes = strings(&[
        ("viewBox", "0 0 24 24"),
        ("class", "icon"),
        ("id", "FooBar"),
    ]);

    let svg = icon_renderer.render_icon("foo", &attributes).unwrap();

    assert_eq!(
        "<svg viewBox=\"0 0 24 24\" class=\"icon\" id=\"FooBar\" aria-hidden=\"true\"><path d=\"M0 0L12 12\"/></svg>",
        svg
    );
}

#[rstest]
fn testRenderIconRendersTheSameIconOnlyOnceUntilReset() {
    let gets: &'static AtomicUsize = Box::leak(Box::new(AtomicUsize::new(0)));
    let registry = CountingRegistry {
        inner: InMemoryIconRegistry::new(vec![(
            "foo",
            Icon::new("<path d=\"M0 0L12 12\"/>", none()),
        )]),
        gets,
    };
    let icon_renderer = IconRenderer::new(Box::new(registry), IconRendererOptions::default());

    let svg = icon_renderer
        .render_icon("foo", &strings(&[("class", "icon")]))
        .unwrap();
    assert_eq!(
        "<svg class=\"icon\" aria-hidden=\"true\"><path d=\"M0 0L12 12\"/></svg>",
        svg
    );
    assert_eq!(
        svg,
        icon_renderer
            .render_icon("foo", &strings(&[("class", "icon")]))
            .unwrap()
    );
    assert_eq!(
        "<svg class=\"other\" aria-hidden=\"true\"><path d=\"M0 0L12 12\"/></svg>",
        icon_renderer
            .render_icon("foo", &strings(&[("class", "other")]))
            .unwrap()
    );

    icon_renderer.reset();

    assert_eq!(
        svg,
        icon_renderer
            .render_icon("foo", &strings(&[("class", "icon")]))
            .unwrap()
    );
    // $registry->expects($this->exactly(3))->method('get')
    assert_eq!(3, gets.load(Ordering::Relaxed));
}

#[rstest]
fn testRenderIconDoesNotMixUpAttributeValuesOfDifferentTypes() {
    let registry = plain(&[("foo", "<path d=\"M0 0L12 12\"/>")]);
    let icon_renderer = renderer(registry, none(), none(), none(), none());

    assert_eq!(
        "<svg hidden aria-hidden=\"true\"><path d=\"M0 0L12 12\"/></svg>",
        icon_renderer
            .render_icon("foo", &array(vec![("hidden", Value::Bool(true))]))
            .unwrap()
    );
    assert_eq!(
        "<svg hidden=\"1\" aria-hidden=\"true\"><path d=\"M0 0L12 12\"/></svg>",
        icon_renderer
            .render_icon("foo", &strings(&[("hidden", "1")]))
            .unwrap()
    );
}

#[rstest]
fn testRenderIconWithDefaultAttributes() {
    let registry = plain(&[("foo", "<path d=\"M0 0L12 12\"/>")]);
    let icon_renderer = renderer(
        registry,
        strings(&[("viewBox", "0 0 24 24"), ("class", "icon")]),
        none(),
        none(),
        none(),
    );

    let svg = icon_renderer.render_icon("foo", &none()).unwrap();

    assert_eq!(
        "<svg viewBox=\"0 0 24 24\" class=\"icon\" aria-hidden=\"true\"><path d=\"M0 0L12 12\"/></svg>",
        svg
    );
}

/// `provideRenderIconWithAttributeCascadeCases()`.
#[rstest]
#[case::no_attributes(none(), none(), none(), none(), "<svg>")]
#[case::icon_attributes_are_used(strings(&[("ico", "ICO")]), none(), none(), none(), "<svg ico=\"ICO\">")]
#[case::default_attributes_are_used(none(), strings(&[("def", "DEF")]), none(), none(), "<svg def=\"DEF\">")]
#[case::default_attributes_overwrite_icon_attributes(strings(&[("ico", "ICO")]), strings(&[("ico", "DEF")]), none(), none(), "<svg ico=\"DEF\">")]
#[case::default_attributes_removes_icon_attributes(strings(&[("ico", "ICO")]), array(vec![("ico", Value::Bool(false))]), none(), none(), "<svg>")]
#[case::default_attributes_are_merged_with_icon_attributes(strings(&[("ico", "ICO"), ("foo", "ICO")]), strings(&[("ico", "DEF"), ("bar", "DEF")]), none(), none(), "<svg ico=\"DEF\" foo=\"ICO\" bar=\"DEF\">")]
#[case::icon_set_attributes_are_used(none(), none(), strings(&[("ico", "SET")]), none(), "<svg ico=\"SET\">")]
#[case::icon_set_attributes_overwrite_icon_attributes(strings(&[("ico", "ICO")]), none(), strings(&[("ico", "SET")]), none(), "<svg ico=\"SET\">")]
#[case::icon_set_attributes_overwrite_default_attributes(none(), strings(&[("ico", "DEF")]), strings(&[("ico", "SET")]), none(), "<svg ico=\"SET\">")]
#[case::icon_set_attributes_are_merged_with_icon_attributes(strings(&[("ico", "ICO"), ("foo", "ICO")]), none(), strings(&[("ico", "SET"), ("bar", "SET")]), none(), "<svg ico=\"SET\" foo=\"ICO\" bar=\"SET\">")]
#[case::icon_set_attributes_are_merged_with_default_attributes(none(), strings(&[("ico", "DEF"), ("foo", "DEF")]), strings(&[("ico", "SET"), ("bar", "SET")]), none(), "<svg ico=\"SET\" foo=\"DEF\" bar=\"SET\">")]
#[case::icon_set_attributes_are_merged_with_default_attributes_and_icon_attributes(strings(&[("ico", "ICO"), ("foo", "ICO")]), strings(&[("ico", "DEF"), ("bar", "DEF")]), strings(&[("ico", "SET"), ("baz", "SET")]), none(), "<svg ico=\"SET\" foo=\"ICO\" bar=\"DEF\" baz=\"SET\">")]
#[case::render_attributes_are_used(none(), none(), none(), strings(&[("ren", "REN")]), "<svg ren=\"REN\">")]
#[case::render_attributes_overwrite_icon_attributes(strings(&[("ico", "ICO")]), none(), none(), strings(&[("ico", "REN")]), "<svg ico=\"REN\">")]
#[case::render_attributes_overwrite_default_attributes(none(), strings(&[("ico", "DEF")]), none(), strings(&[("ico", "REN")]), "<svg ico=\"REN\">")]
#[case::render_attributes_overwrite_icon_set_attributes(none(), none(), strings(&[("ico", "SET")]), strings(&[("ico", "REN")]), "<svg ico=\"REN\">")]
#[case::render_attributes_are_merged_with_icon_attributes(strings(&[("ico", "ICO"), ("foo", "ICO")]), none(), none(), strings(&[("ico", "REN"), ("bar", "REN")]), "<svg ico=\"REN\" foo=\"ICO\" bar=\"REN\">")]
#[case::render_attributes_are_merged_with_default_attributes(none(), strings(&[("ico", "DEF"), ("foo", "DEF")]), none(), strings(&[("ico", "REN"), ("bar", "REN")]), "<svg ico=\"REN\" foo=\"DEF\" bar=\"REN\">")]
#[case::render_attributes_are_merged_with_icon_set_attributes(none(), none(), strings(&[("ico", "SET"), ("foo", "SET")]), strings(&[("ico", "REN"), ("bar", "REN")]), "<svg ico=\"REN\" foo=\"SET\" bar=\"REN\">")]
#[case::render_attributes_are_merged_with_default_attributes_and_icon_attributes(strings(&[("ico", "ICO"), ("foo", "ICO")]), strings(&[("ico", "DEF"), ("bar", "DEF")]), none(), strings(&[("ico", "REN"), ("baz", "REN")]), "<svg ico=\"REN\" foo=\"ICO\" bar=\"DEF\" baz=\"REN\">")]
#[case::render_attributes_are_merged_with_icon_set_attributes_and_default_attributes(none(), strings(&[("ico", "DEF"), ("foo", "DEF")]), strings(&[("ico", "SET"), ("bar", "SET")]), strings(&[("ico", "REN"), ("baz", "REN")]), "<svg ico=\"REN\" foo=\"DEF\" bar=\"SET\" baz=\"REN\">")]
#[case::render_attributes_are_merged_with_icon_set_attributes_and_icon_attributes(strings(&[("ico", "ICO"), ("foo", "ICO")]), none(), strings(&[("ico", "SET"), ("bar", "SET")]), strings(&[("ico", "REN"), ("baz", "REN")]), "<svg ico=\"REN\" foo=\"ICO\" bar=\"SET\" baz=\"REN\">")]
#[case::render_attributes_are_merged_with_icon_set_attributes_and_default_attributes_and_icon_attributes(strings(&[("ico", "ICO"), ("foo", "ICO")]), strings(&[("ico", "DEF"), ("bar", "DEF")]), strings(&[("ico", "SET"), ("baz", "SET")]), strings(&[("ico", "REN"), ("qux", "REN")]), "<svg ico=\"REN\" foo=\"ICO\" bar=\"DEF\" baz=\"SET\" qux=\"REN\">")]
fn testRenderIconWithAttributeCascade(
    #[case] icon_attributes: PhpArray,
    #[case] default_attributes: PhpArray,
    #[case] icon_set_attributes: PhpArray,
    #[case] render_attributes: PhpArray,
    #[case] expected_tag: &str,
) {
    let registry = create_registry(vec![("ux:icon", "", icon_attributes)]);
    let icon_renderer = renderer(
        registry,
        default_attributes,
        none(),
        nested(vec![("ux", icon_set_attributes)]),
        none(),
    );

    let svg = icon_renderer
        .render_icon("ux:icon", &render_attributes)
        .unwrap();
    let svg = without_aria_hidden(&svg);
    assert!(svg.starts_with(expected_tag), "{svg}");
}

/// `provideAriaHiddenCases()`.
#[rstest]
#[case::no_attributes(
    none(),
    none(),
    "<svg aria-hidden=\"true\"><path d=\"M0 0L12 12\"/></svg>"
)]
#[case::no_attributes_and_icon_attribute(strings(&[("aria-hidden", "false")]), none(), "<svg aria-hidden=\"false\"><path d=\"M0 0L12 12\"/></svg>")]
#[case::no_attributes_and_icon_label(strings(&[("aria-label", "foo")]), none(), "<svg aria-label=\"foo\"><path d=\"M0 0L12 12\"/></svg>")]
#[case::omitted_aria_label_is_not_a_textual_alternative(none(), array(vec![("aria-label", Value::Bool(false))]), "<svg aria-hidden=\"true\"><path d=\"M0 0L12 12\"/></svg>")]
#[case::aria_hidden_attribute(none(), strings(&[("aria-hidden", "true")]), "<svg aria-hidden=\"true\"><path d=\"M0 0L12 12\"/></svg>")]
#[case::aria_hidden_attribute_and_icon_attribute(strings(&[("aria-hidden", "false")]), strings(&[("aria-hidden", "true")]), "<svg aria-hidden=\"true\"><path d=\"M0 0L12 12\"/></svg>")]
#[case::aria_hidden_false_aria_label(none(), strings(&[("aria-hidden", "false"), ("aria-label", "foo")]), "<svg aria-hidden=\"false\" aria-label=\"foo\"><path d=\"M0 0L12 12\"/></svg>")]
#[case::title_attribute(none(), strings(&[("title", "foo")]), "<svg title=\"foo\"><path d=\"M0 0L12 12\"/></svg>")]
#[case::aria_labelledby_attribute(none(), strings(&[("aria-labelledby", "foo")]), "<svg aria-labelledby=\"foo\"><path d=\"M0 0L12 12\"/></svg>")]
#[case::aria_label_attribute(none(), strings(&[("aria-label", "foo")]), "<svg aria-label=\"foo\"><path d=\"M0 0L12 12\"/></svg>")]
fn testRenderIconWithAutoAriaHidden(
    #[case] icon_attributes: PhpArray,
    #[case] attributes: PhpArray,
    #[case] expected_svg: &str,
) {
    let registry = create_registry(vec![("foo", "<path d=\"M0 0L12 12\"/>", icon_attributes)]);
    let icon_renderer = renderer(registry, none(), none(), none(), none());

    let svg = icon_renderer.render_icon("foo", &attributes).unwrap();
    assert_eq!(expected_svg, svg);
}

#[rstest]
fn testRenderIconWithAliases() {
    let registry = plain(&[
        ("foo", "<path d=\"M0 FOO\"/>"),
        ("bar", "<path d=\"M0 BAR\"/>"),
        ("baz", "<path d=\"M0 BAZ\"/>"),
    ]);
    let icon_renderer = renderer(registry, none(), strings(&[("foo", "bar")]), none(), none());

    let svg = icon_renderer.render_icon("bar", &none()).unwrap();
    assert_eq!("<svg aria-hidden=\"true\"><path d=\"M0 BAR\"/></svg>", svg);

    let svg = icon_renderer.render_icon("foo", &none()).unwrap();
    assert_eq!("<svg aria-hidden=\"true\"><path d=\"M0 BAR\"/></svg>", svg);

    let svg = icon_renderer.render_icon("baz", &none()).unwrap();
    assert_eq!("<svg aria-hidden=\"true\"><path d=\"M0 BAZ\"/></svg>", svg);
}

/// `provideRenderIconWithIconSetAttributes()`.
#[rstest]
#[case::icon_set_attributes_a_b(
    "a:b",
    none(),
    "<svg class=\"icons_a\" x=\"a\" aria-hidden=\"true\"><path d=\"a:b\"/></svg>"
)]
#[case::icon_set_attributes_a_b_c(
    "a:b:c",
    none(),
    "<svg class=\"icons_a\" x=\"a\" aria-hidden=\"true\"><path d=\"a:b:c\"/></svg>"
)]
#[case::icon_set_attributes_and_render_attributes(
    "a:b",
    strings(&[("class", "render"), ("y", "a")]),
    "<svg class=\"render\" x=\"a\" y=\"a\" aria-hidden=\"true\"><path d=\"a:b\"/></svg>"
)]
fn testRenderIconWithIconSetAttributes(
    #[case] name: &str,
    #[case] attributes: PhpArray,
    #[case] expected_svg: &str,
) {
    let registry = plain(&[
        ("a", "<path d=\"a\"/>"),
        ("a:b", "<path d=\"a:b\"/>"),
        ("a:b:c", "<path d=\"a:b:c\"/>"),
    ]);
    let default_icon_attributes = strings(&[("class", "def"), ("x", "def_x")]);
    let icon_sets_attributes = nested(vec![
        ("a", strings(&[("class", "icons_a"), ("x", "a")])),
        ("a:b", strings(&[("class", "icons_ab"), ("x", "ab")])),
    ]);

    let icon_renderer = renderer(
        registry,
        default_icon_attributes,
        none(),
        icon_sets_attributes,
        none(),
    );

    let svg = icon_renderer.render_icon(name, &attributes).unwrap();
    assert_eq!(expected_svg, svg);
}

/// `$iconSuffixAttributes` for heroicons with these suffixes.
fn heroicons(suffixes: Vec<(&str, PhpArray)>) -> PhpArray {
    nested(vec![("heroicons", nested(suffixes))])
}

/// `provideRenderIconWithSuffixCases()`.
#[rstest]
#[case::no_suffix_matches_empty_string_suffix(
    "heroicons:arrow-right",
    "<svg class=\"icon-outline\"><path d=\"outline\"/></svg>"
)]
#[case::solid_suffix_matches(
    "heroicons:arrow-right-solid",
    "<svg class=\"icon-solid\"><path d=\"solid\"/></svg>"
)]
#[case::longest_suffix_wins_20_solid_over_solid(
    "heroicons:arrow-right-20-solid",
    "<svg class=\"icon-20 icon-solid\"><path d=\"20-solid\"/></svg>"
)]
fn testRenderIconWithSuffixes(#[case] name: &str, #[case] expected_svg: &str) {
    let registry = plain(&[
        ("heroicons:arrow-right", "<path d=\"outline\"/>"),
        ("heroicons:arrow-right-solid", "<path d=\"solid\"/>"),
        ("heroicons:arrow-right-20-solid", "<path d=\"20-solid\"/>"),
    ]);
    let icon_suffix_attributes = heroicons(vec![
        ("20-solid", strings(&[("class", "icon-20 icon-solid")])),
        ("solid", strings(&[("class", "icon-solid")])),
        ("", strings(&[("class", "icon-outline")])),
    ]);
    let icon_renderer = renderer(registry, none(), none(), none(), icon_suffix_attributes);

    let svg = icon_renderer.render_icon(name, &none()).unwrap();
    assert_eq!(expected_svg, without_aria_hidden(&svg));
}

#[rstest]
fn testRenderIconWithSuffixAttributeCascade() {
    let registry = create_registry(vec![(
        "heroicons:arrow-solid",
        "<path d=\"solid\"/>",
        strings(&[("ico", "ICON")]),
    )]);
    let default_attributes = strings(&[("def", "DEF")]);
    let icon_sets_attributes = nested(vec![("heroicons", strings(&[("set", "SET")]))]);
    let icon_suffix_attributes = heroicons(vec![("solid", strings(&[("suf", "SUF")]))]);
    let icon_renderer = renderer(
        registry,
        default_attributes,
        none(),
        icon_sets_attributes,
        icon_suffix_attributes,
    );

    let svg = icon_renderer
        .render_icon("heroicons:arrow-solid", &strings(&[("ren", "REN")]))
        .unwrap();
    let svg = without_aria_hidden(&svg);

    let end = svg.find('>').unwrap() + 1;
    assert_eq!(
        "<svg ico=\"ICON\" def=\"DEF\" set=\"SET\" suf=\"SUF\" ren=\"REN\">",
        &svg[..end]
    );
}

#[rstest]
fn testRenderIconWithSuffixOverwritesCascade() {
    let registry = plain(&[("heroicons:arrow-solid", "<path d=\"solid\"/>")]);
    let default_attributes = strings(&[("class", "default")]);
    let icon_sets_attributes = nested(vec![("heroicons", strings(&[("class", "icon-set")]))]);
    let icon_suffix_attributes = heroicons(vec![("solid", strings(&[("class", "icon-solid")]))]);
    let icon_renderer = renderer(
        registry,
        default_attributes,
        none(),
        icon_sets_attributes,
        icon_suffix_attributes,
    );

    let svg = icon_renderer
        .render_icon("heroicons:arrow-solid", &none())
        .unwrap();

    assert_eq!(
        "<svg class=\"icon-solid\"><path d=\"solid\"/></svg>",
        without_aria_hidden(&svg)
    );
}

#[rstest]
fn testRenderIconWithSuffixAndRenderTimeOverwrite() {
    let registry = plain(&[("heroicons:arrow-solid", "<path d=\"solid\"/>")]);
    let icon_suffix_attributes = heroicons(vec![("solid", strings(&[("class", "icon-solid")]))]);
    let icon_renderer = renderer(registry, none(), none(), none(), icon_suffix_attributes);

    let svg = icon_renderer
        .render_icon("heroicons:arrow-solid", &strings(&[("class", "custom")]))
        .unwrap();

    assert_eq!(
        "<svg class=\"custom\"><path d=\"solid\"/></svg>",
        without_aria_hidden(&svg)
    );
}

#[rstest]
fn testRenderIconWithoutSuffixesRemainsBackwardsCompatible() {
    let registry = plain(&[("heroicons:arrow", "<path d=\"arrow\"/>")]);
    let icon_renderer = renderer(
        registry,
        strings(&[("class", "icon")]),
        none(),
        nested(vec![("heroicons", strings(&[("fill", "none")]))]),
        none(),
    );

    let svg = icon_renderer
        .render_icon("heroicons:arrow", &none())
        .unwrap();

    assert_eq!(
        "<svg class=\"icon\" fill=\"none\"><path d=\"arrow\"/></svg>",
        without_aria_hidden(&svg)
    );
}

#[rstest]
fn testRenderIconWithSuffixAndAliases() {
    let registry = plain(&[("heroicons:arrow-solid", "<path d=\"solid\"/>")]);
    let icon_aliases = strings(&[("arrow", "heroicons:arrow-solid")]);
    let icon_suffix_attributes = heroicons(vec![("solid", strings(&[("class", "icon-solid")]))]);
    let icon_renderer = renderer(
        registry,
        none(),
        icon_aliases,
        none(),
        icon_suffix_attributes,
    );

    let svg = icon_renderer.render_icon("arrow", &none()).unwrap();

    assert_eq!(
        "<svg class=\"icon-solid\"><path d=\"solid\"/></svg>",
        without_aria_hidden(&svg)
    );
}

#[rstest]
fn testRenderIconWithNoMatchingSuffix() {
    let registry = plain(&[("heroicons:arrow-unknown", "<path d=\"unknown\"/>")]);
    let icon_suffix_attributes = heroicons(vec![("solid", strings(&[("class", "icon-solid")]))]);
    let icon_renderer = renderer(
        registry,
        strings(&[("class", "default")]),
        none(),
        none(),
        icon_suffix_attributes,
    );

    let svg = icon_renderer
        .render_icon("heroicons:arrow-unknown", &none())
        .unwrap();

    assert_eq!(
        "<svg class=\"default\"><path d=\"unknown\"/></svg>",
        without_aria_hidden(&svg)
    );
}

#[rstest]
fn testRenderIconWithSuffixOnIconSetWithoutSuffixes() {
    let registry = plain(&[("other:icon-solid", "<path d=\"solid\"/>")]);
    let icon_suffix_attributes = heroicons(vec![("solid", strings(&[("class", "icon-solid")]))]);
    let icon_renderer = renderer(registry, none(), none(), none(), icon_suffix_attributes);

    let svg = icon_renderer
        .render_icon("other:icon-solid", &none())
        .unwrap();

    assert_eq!("<svg><path d=\"solid\"/></svg>", without_aria_hidden(&svg));
}
