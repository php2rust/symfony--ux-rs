//! Port of tests/Twig/TemplateIntegrationTest.php: renders the themes
//! through a Twig environment and checks the HTML.
//!
//! Upstream: symfony/ux-pagination tests/Twig/TemplateIntegrationTest.php

#![expect(
    clippy::disallowed_types,
    reason = "adapters are shared (Arc), as PHP shares objects"
)]

use std::rc::Rc;
use std::sync::Arc;

use php_value::object::Closure;
use php_value::{Key, PhpArray, Value};
use rstest::rstest;
use symfony_ux_pagination::adapter::ArrayPaginationAdapter;
use symfony_ux_pagination::navigation::PaginationUrlGenerator;
use symfony_ux_pagination::twig::{PaginationRenderer, RenderOptions};
use twig::Environment;
use twig::markup::Markup;

use crate::support::{assoc, range};
use crate::twig::support::{
    cursor_pagination, environment, id_rows, numbered, pagination_of_range, url_generator,
};

const DEFAULT: &str = "@UXPagination/theme/default.html.twig";
const BOOTSTRAP: &str = "@UXPagination/theme/bootstrap.html.twig";
const TAILWIND: &str = "@UXPagination/theme/tailwind.html.twig";

/// `setUp()`: the bundle themes, `strict_variables` and the `|trans`
/// stub.
fn twig() -> Rc<Environment> {
    environment("themes")
}

/// `new PaginationRenderer($twig)`.
fn renderer(twig: Rc<Environment>) -> PaginationRenderer {
    PaginationRenderer::new(twig, None)
}

/// `renderPagination($pagination, theme: $theme)` with `setUp()`'s
/// environment.
fn render(pagination: &Value, options: &RenderOptions) -> String {
    renderer(twig())
        .render_pagination(pagination, options)
        .unwrap()
}

/// The options with only `theme`.
fn theme(theme: &str) -> RenderOptions {
    RenderOptions {
        theme: Some(theme.to_owned()),
        ..RenderOptions::default()
    }
}

/// A PHP array with string keys.
fn array(entries: &[(&str, Value)]) -> PhpArray {
    let Value::Array(array) = assoc(entries) else {
        unreachable!("assoc() is an array");
    };
    array
}

/// `renderTheme($theme, range(1, $count), $page, $perPage)`.
fn render_theme(theme_name: &str, count: i64, page: i64, per_page: i64) -> String {
    render(&numbered(count, page, per_page), &theme(theme_name))
}

/// A numbered pagination of `range(1, $count)` under `$basePath`.
fn numbered_under(count: i64, page: i64, base_path: &str) -> Value {
    Value::new_object(pagination_of_range(
        count,
        page,
        10,
        PaginationUrlGenerator::with_base_path(base_path),
        false,
    ))
}

/// A lookahead pagination of `range(1, $count)` under `/items`.
fn lookahead(count: i64, page: i64, query_param: Option<&str>) -> Value {
    Value::new_object(pagination_of_range(
        count,
        page,
        10,
        url_generator("/items", query_param),
        true,
    ))
}

/// A cursor pagination of `$source` by `id` with the array adapter.
fn cursor(source: Value) -> Value {
    cursor_pagination(source, Arc::new(ArrayPaginationAdapter::new()))
}

/// `assertMatchesRegularExpression('/<nav[^>]+class="[^"]*$class[^"]*"/', $html)`.
fn nav_has_class(html: &str, class: &str) -> bool {
    html.match_indices("<nav").any(|(start, _)| {
        let tag = &html[start..];
        let tag = &tag[..tag.find('>').unwrap_or(tag.len())];
        tag.match_indices("class=\"").any(|(at, quote)| {
            let value = &tag[at + quote.len()..];
            value[..value.find('"').unwrap_or(value.len())].contains(class)
        })
    })
}

#[test]
fn testDefaultTemplateRendersNativeNavigationWithoutRuntimeAttributes() {
    let html = render_theme(DEFAULT, 50, 2, 10);

    assert!(!html.contains("data-controller="));
    assert!(!html.contains("data-current-page="));
    assert!(!html.contains("data-total-pages="));
    assert!(!html.contains("role=\"navigation\""));
}

#[rstest]
#[case::default(DEFAULT)]
#[case::bootstrap(BOOTSTRAP)]
#[case::tailwind(TAILWIND)]
fn testEveryThemeKeepsTheSharedServerRenderedContract(#[case] theme_name: &str) {
    let html = render_theme(theme_name, 50, 2, 10);

    assert!(html.contains("<nav"), "{html}");
    assert!(!html.contains("role=\"navigation\""));
    assert!(html.contains("aria-label="));
    assert!(html.contains("rel=\"prev\""));
    assert!(html.contains("rel=\"next\""));
    assert!(!html.contains("symfony--ux-pagination--pagination"));
}

#[rstest]
#[case::default(DEFAULT)]
#[case::bootstrap(BOOTSTRAP)]
#[case::tailwind(TAILWIND)]
fn testEveryThemeSupportsLookaheadPagination(#[case] theme_name: &str) {
    let html = render(&lookahead(50, 2, None), &theme(theme_name));

    assert!(html.contains("<nav"), "{html}");
    assert!(html.contains("rel=\"prev\""));
    assert!(html.contains("rel=\"next\""));
    assert!(!html.contains("aria-current=\"page\""));
}

#[rstest]
#[case::default(DEFAULT)]
#[case::bootstrap(BOOTSTRAP)]
#[case::tailwind(TAILWIND)]
fn testEveryThemeSupportsCursorPagination(#[case] theme_name: &str) {
    let html = render(&cursor(id_rows(30)), &theme(theme_name));

    assert!(html.contains("<nav"), "{html}");
    assert!(html.contains("rel=\"next\""));
    assert!(html.contains("cursor="));
    assert!(!html.contains("aria-current=\"page\""));
}

#[rstest]
#[case::default(DEFAULT)]
#[case::bootstrap(BOOTSTRAP)]
#[case::tailwind(TAILWIND)]
fn testEveryThemeHidesSinglePageNavigation(#[case] theme_name: &str) {
    let html = render_theme(theme_name, 5, 1, 10);

    assert!(!html.contains("<nav"), "{html}");
}

#[rstest]
#[case::default(DEFAULT)]
#[case::bootstrap(BOOTSTRAP)]
#[case::tailwind(TAILWIND)]
fn testEveryThemeHidesSingleLookaheadPage(#[case] theme_name: &str) {
    let html = render(&lookahead(5, 1, None), &theme(theme_name));

    assert!(!html.contains("<nav"), "{html}");
}

#[rstest]
#[case::default(DEFAULT)]
#[case::bootstrap(BOOTSTRAP)]
#[case::tailwind(TAILWIND)]
fn testEveryThemeHidesSingleCursorPage(#[case] theme_name: &str) {
    let html = render(&cursor(id_rows(1)), &theme(theme_name));

    assert!(!html.contains("<nav"), "{html}");
}

#[rstest]
#[case::default(DEFAULT)]
#[case::bootstrap(BOOTSTRAP)]
#[case::tailwind(TAILWIND)]
fn testEveryThemeCanHideTheResultSummary(#[case] theme_name: &str) {
    let html = render(
        &numbered(50, 2, 10),
        &RenderOptions {
            show_info: false,
            ..theme(theme_name)
        },
    );

    assert!(!html.contains("Showing 11-20 of 50"), "{html}");
}

#[test]
fn testStandardTemplateDoesNotEmitPaginationJavaScriptHooks() {
    let html = render(&numbered(50, 2, 10), &RenderOptions::default());

    assert!(!html.contains("data-controller="));
    assert!(!html.contains("data-action="));
    assert!(!html.contains("data-announcement-template="));
}

#[test]
fn testIntegrationDataAttributesRemainPlain() {
    let html = render(
        &numbered(50, 2, 10),
        &RenderOptions {
            attributes: array(&[("data-turbo-frame", Value::from("products"))]),
            ..RenderOptions::default()
        },
    );

    assert!(html.contains("data-turbo-frame=\"products\""), "{html}");
}

#[rstest]
#[case::default(DEFAULT)]
#[case::bootstrap(BOOTSTRAP)]
#[case::tailwind(TAILWIND)]
fn testAttributesAreRenderedByEveryTheme(#[case] theme_name: &str) {
    let html = render(
        &numbered(50, 2, 10),
        &RenderOptions {
            attributes: array(&[
                ("id", Value::from("product-pages")),
                ("data-turbo-frame", Value::from("products")),
            ]),
            ..theme(theme_name)
        },
    );

    assert!(html.contains("id=\"product-pages\""), "{html}");
    assert!(html.contains("data-turbo-frame=\"products\""), "{html}");
}

#[rstest]
#[case::default(DEFAULT)]
#[case::bootstrap(BOOTSTRAP)]
#[case::tailwind(TAILWIND)]
fn testCustomClassAlwaysDecoratesTheNavigationElement(#[case] theme_name: &str) {
    let html = render(
        &numbered(50, 2, 10),
        &RenderOptions {
            attributes: array(&[("class", Value::from("product-pages"))]),
            ..theme(theme_name)
        },
    );

    assert!(nav_has_class(&html, "product-pages"), "{html}");
}

#[test]
fn testDefaultTemplateRendersPageLinksWithoutClientState() {
    let html = render_theme(DEFAULT, 50, 3, 10);

    assert!(html.contains("href=\"/items?page=2\""), "{html}");
    assert!(html.contains("href=\"/items?page=4\""), "{html}");
    assert!(!html.contains("data-page="));
    assert!(html.contains("aria-current=\"page\""));
}

#[test]
fn testDefaultTemplateRendersRelPrevNext() {
    let html = render_theme(DEFAULT, 50, 3, 10);

    assert!(html.contains("rel=\"prev\""));
    assert!(html.contains("rel=\"next\""));
}

#[test]
fn testBootstrapTemplateRendersWithBootstrapClasses() {
    let html = render_theme(BOOTSTRAP, 50, 2, 10);

    assert!(html.contains("class=\"pagination"), "{html}");
    assert!(html.contains("page-item"));
    assert!(html.contains("page-link"));
    assert!(!html.contains("data-controller="));
}

#[test]
fn testTailwindTemplateRendersFocusRingClasses() {
    let html = render_theme(TAILWIND, 50, 2, 10);

    assert!(html.contains("focus:ring-2"), "{html}");
    assert!(!html.contains("data-controller="));
}

#[test]
fn testExplicitBundleThemePathIsRendered() {
    let twig = environment("fixture_bundle");
    let pagination = Value::new_object(pagination_of_range(
        5,
        1,
        5,
        PaginationUrlGenerator::with_base_path("/items"),
        false,
    ));

    let html = renderer(twig)
        .render_pagination(&pagination, &theme("@UXPagination/theme/custom.html.twig"))
        .unwrap();

    assert_eq!("custom template", html.trim());
}

#[test]
fn testApplicationTemplateCanComposePartials() {
    let twig = environment("compose");

    let html = renderer(twig)
        .render_pagination(
            &numbered_under(30, 2, "/products"),
            &theme("pagination/product.html.twig"),
        )
        .unwrap();

    assert!(html.contains("class=\"product-summary\""), "{html}");
    assert!(html.contains("class=\"product-page\""));
    assert!(html.contains("aria-current=\"page\""));
    assert!(html.contains("rel=\"next\""));
}

#[test]
fn testApplicationTemplateCanExtendTheDefaultBlocks() {
    let twig = environment("extend_info");

    let html = renderer(twig)
        .render_pagination(
            &numbered_under(30, 2, "/products"),
            &theme("pagination/product.html.twig"),
        )
        .unwrap();

    assert!(
        html.contains("<p class=\"product-summary\">Product catalogue</p>"),
        "{html}"
    );
    assert!(html.contains("class=\"ux-pagination__list\""));
    assert!(html.contains("aria-current=\"page\""));
}

#[test]
fn testExtendedThemeOverridesTheLabelBlocks() {
    let renderer = renderer(environment("label_blocks"));
    let application = theme("pagination/application.html.twig");

    let html = renderer
        .render_pagination(&numbered_under(30, 2, "/products"), &application)
        .unwrap();

    assert!(html.contains("&lsaquo; Previous"), "{html}");
    assert!(html.contains("Next &rsaquo;"));
    assert!(!html.contains("&larr;"));

    let html = renderer
        .render_pagination(&numbered_under(30, 1, "/products"), &application)
        .unwrap();

    // The disabled previous control uses the same overridden label.
    assert!(html.contains("ux-pagination__link--disabled"), "{html}");
    assert!(html.contains("&lsaquo; Previous"));
}

#[test]
fn testExtendedThemeOverridesThePageLabelWithLinkContext() {
    let html = renderer(environment("page_label"))
        .render_pagination(
            &numbered_under(30, 2, "/products"),
            &theme("pagination/application.html.twig"),
        )
        .unwrap();

    assert!(html.contains("aria-current=\"page\">p2<"), "{html}");
    assert!(html.contains(">p1</a>"));
    assert!(html.contains(">p3</a>"));
}

#[rstest]
#[case::default("documented_blocks_default")]
#[case::bootstrap("documented_blocks_bootstrap")]
#[case::tailwind("documented_blocks_tailwind")]
fn testEveryThemeExposesTheDocumentedBlocks(#[case] set: &str) {
    let html = renderer(environment(set))
        .render_pagination(
            &numbered_under(30, 2, "/products"),
            &theme("pagination/application.html.twig"),
        )
        .unwrap();

    for block in [
        "pagination",
        "info",
        "navigation",
        "previous",
        "pages",
        "next",
    ] {
        assert!(
            html.contains(&format!("data-block=\"{block}\"")),
            "{block}: {html}"
        );
    }
}

#[test]
fn testExplicitCustomTemplatePathIsPreserved() {
    let twig = environment("fixture_app");
    let pagination = Value::new_object(pagination_of_range(
        5,
        1,
        5,
        PaginationUrlGenerator::with_base_path("/items"),
        false,
    ));

    let html = renderer(twig)
        .render_pagination(&pagination, &theme("@App/explicit.html.twig"))
        .unwrap();

    assert_eq!("explicit template", html.trim());
}

#[test]
fn testSinglePageDoesNotRenderNav() {
    let html = render_theme(DEFAULT, 5, 1, 10);

    assert!(!html.contains("<nav"));
}

#[test]
fn testCustomQueryParameterIsKeptInNativeLinks() {
    let pagination = Value::new_object(pagination_of_range(
        100,
        2,
        10,
        url_generator("/items", Some("p")),
        false,
    ));

    let html = render(&pagination, &theme(DEFAULT));

    assert!(html.contains("href=\"/items?p=3\""), "{html}");
    assert!(!html.contains("data-query-param="));
}

#[test]
fn testApplicationCanAttachItsOwnControllerAttribute() {
    let html = render(
        &numbered(50, 2, 10),
        &RenderOptions {
            attributes: array(&[("data-controller", Value::from("app--catalog"))]),
            ..RenderOptions::default()
        },
    );

    assert!(html.contains("data-controller=\"app--catalog\""), "{html}");
}

/// The adjacent-link template of the documentation
/// (`createTemplate()` in `testDocumentedAdjacentLinkMarkupUsesGuardedResultUrls`).
const ADJACENT_LINKS: &str = "{% if pagination.hasPrevious %}
    <a href=\"{{ pagination.previousUrl }}\" rel=\"prev\">Previous</a>
{% endif %}
{% if pagination.hasNext %}
    <a href=\"{{ pagination.nextUrl }}\" rel=\"next\">Next</a>
{% endif %}";

#[test]
fn testDocumentedAdjacentLinkMarkupUsesGuardedResultUrls() {
    let twig = twig();
    let mut context = PhpArray::new();
    context.insert("pagination", numbered(30, 2, 10));

    let html = twig
        .create_template(ADJACENT_LINKS.as_bytes(), None)
        .unwrap()
        .render(&twig, context)
        .unwrap();
    let html = String::from_utf8_lossy(&html);

    assert!(html.contains("href=\"/items\" rel=\"prev\""), "{html}");
    assert!(html.contains("href=\"/items?page=3\" rel=\"next\""));
}

#[test]
fn testDefaultTemplateAdaptsToLookaheadPagination() {
    let html = render(&lookahead(100, 2, None), &RenderOptions::default());

    assert!(html.contains("href=\"/items\""), "{html}");
    assert!(html.contains("href=\"/items?page=3\""));
    assert!(!html.contains("data-controller="));
    assert!(!html.contains("data-page="));
}

#[test]
fn testLookaheadPaginationKeepsTheCustomQueryParameter() {
    let html = render(&lookahead(100, 2, Some("p")), &RenderOptions::default());

    assert!(html.contains("href=\"/items?p=3\""), "{html}");
    assert!(!html.contains("data-query-param="));
}

#[test]
fn testDefaultTemplateAdaptsToCursorPagination() {
    let html = render(&cursor(range(1, 100)), &RenderOptions::default());

    assert!(!html.contains("data-controller="));
    assert!(!html.contains("data-current-page"));
    assert!(!html.contains("data-page"));
    assert!(!html.contains("data-query-param"));
}

#[test]
fn testLinkAttributesKeepHrefFallbackAndAddLiveActions() {
    let link_attributes = Closure::object(|arguments| {
        let page = match arguments.first() {
            Some(Value::Array(link)) => {
                link.get(&Key::from("page")).cloned().unwrap_or(Value::Null)
            }
            _ => Value::Null,
        };
        assoc(&[
            ("data-action", Value::from("live#action:prevent")),
            ("data-live-action-param", Value::from("goToPage")),
            ("data-live-page-param", page),
        ])
    });

    let html = render(
        &numbered(50, 2, 10),
        &RenderOptions {
            link_attributes,
            ..RenderOptions::default()
        },
    );

    assert!(html.contains("href=\"/items\""), "{html}");
    assert!(html.contains("href=\"/items?page=3\""));
    assert!(html.contains("data-action=\"live#action:prevent\""));
    assert!(html.contains("data-live-action-param=\"goToPage\""));
    assert!(html.contains("data-live-page-param=\"1\""));
    assert!(html.contains("data-live-page-param=\"3\""));
    assert!(!html.contains("symfony--ux-pagination--pagination"));
}

#[test]
fn testAttributeValuesAreEscapedAndClassesAreMerged() {
    let html = render(
        &numbered(50, 2, 10),
        &RenderOptions {
            attributes: array(&[
                ("class", Value::from("product-pages")),
                ("data-label", Value::from("\"><script>alert(1)</script>")),
            ]),
            navigation_attributes: array(&[("class", Value::from("product-pages__controls"))]),
            link_attributes: assoc(&[
                ("class", Value::from("product-pages__link")),
                ("data-label", Value::from("A&B")),
            ]),
            ..RenderOptions::default()
        },
    );

    assert!(
        html.contains("class=\"ux-pagination product-pages\""),
        "{html}"
    );
    assert!(html.contains("class=\"ux-pagination__list product-pages__controls\""));
    assert!(html.contains("class=\"ux-pagination__link product-pages__link\""));
    assert!(html.contains("data-label=\"&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;\""));
    assert!(html.contains("data-label=\"A&amp;B\""));
    assert!(!html.contains("<script>alert(1)</script>"));
}

#[rstest]
#[case::default(DEFAULT)]
#[case::bootstrap(BOOTSTRAP)]
#[case::tailwind(TAILWIND)]
fn testEveryThemeEscapesAttributeValues(#[case] theme_name: &str) {
    let html = render(
        &numbered(50, 2, 10),
        &RenderOptions {
            attributes: array(&[("data-label", Value::from("\"><script>alert(1)</script>"))]),
            navigation_attributes: array(&[("data-label", Value::from("A&B"))]),
            link_attributes: assoc(&[("data-label", Value::from("\"unsafe\""))]),
            ..theme(theme_name)
        },
    );

    assert!(
        html.contains("data-label=\"&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;\""),
        "{html}"
    );
    assert!(html.contains("data-label=\"A&amp;B\""));
    assert!(html.contains("data-label=\"&quot;unsafe&quot;\""));
    assert!(!html.contains("<script>alert(1)</script>"));
}

#[rstest]
#[case::default(DEFAULT)]
#[case::bootstrap(BOOTSTRAP)]
#[case::tailwind(TAILWIND)]
fn testEveryThemeEscapesTwigMarkupAttributes(#[case] theme_name: &str) {
    let markup = Markup::value("\"><script>alert(1)</script>", "UTF-8");

    let html = render(
        &numbered(50, 2, 10),
        &RenderOptions {
            attributes: array(&[("data-label", markup.clone())]),
            link_attributes: assoc(&[("data-label", markup)]),
            ..theme(theme_name)
        },
    );

    assert!(
        html.contains("data-label=\"&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;\""),
        "{html}"
    );
    assert!(!html.contains("<script>alert(1)</script>"));
}
