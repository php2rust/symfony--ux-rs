//! Port of tests/Twig/PaginationRendererTest.php.
//!
//! Upstream: symfony/ux-pagination tests/Twig/PaginationRendererTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the stub adapter is shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::object::Closure;
use php_value::{Key, PhpArray, Value};
use symfony_ux_pagination::twig::{PaginationRenderer, RenderOptions};

use crate::support::{assert_error, assoc, list, range};
use crate::twig::support::{
    StubCursorAdapter, StubPagination, create_twig, cursor_pagination, info, numbered,
};

const INVALID_ARGUMENT: &str = "InvalidArgumentException";

/// `new PaginationRenderer($this->createTwig($templates))`.
fn renderer(set: &str) -> PaginationRenderer {
    PaginationRenderer::new(create_twig(set), None)
}

/// `new PaginationRenderer($this->createTwig($templates), $defaultTheme)`.
fn renderer_with_default(set: &str, default_theme: &str) -> PaginationRenderer {
    PaginationRenderer::new(create_twig(set), Some(default_theme))
}

/// `createPagination()`: page 1 of `range(1, 100)` by 10 under `/items`.
fn create_pagination() -> Value {
    numbered(100, 1, 10)
}

/// `createCursorPagination()`: a stub adapter that gives `range(1, 10)`
/// and a next cursor.
fn create_cursor_pagination() -> Value {
    cursor_pagination(range(1, 100), Arc::new(StubCursorAdapter))
}

/// The options with only `theme`.
fn theme(theme: &str) -> RenderOptions {
    RenderOptions {
        theme: Some(theme.to_owned()),
        ..RenderOptions::default()
    }
}

/// The options with only `linkAttributes`.
fn link_attributes(value: Value) -> RenderOptions {
    RenderOptions {
        link_attributes: value,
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

/// `static fn (array $link): array => [$name => $link[$key]]`.
fn link_closure(name: &'static str, key: &'static str) -> Value {
    Closure::object(move |arguments| {
        let value = match arguments.first() {
            Some(Value::Array(link)) => link.get(&Key::from(key)).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        };
        assoc(&[(name, value)])
    })
}

#[test]
fn testRenderUsesDefaultTheme() {
    let pagination = create_pagination();

    let result = renderer("info")
        .render_pagination(&pagination, &RenderOptions::default())
        .unwrap();

    assert_eq!(format!("default-theme:{}", info(&pagination)), result);
}

#[test]
fn testRenderWithBootstrapTheme() {
    let pagination = create_pagination();

    let result = renderer("bootstrap_info")
        .render_pagination(
            &pagination,
            &theme("@UXPagination/theme/bootstrap.html.twig"),
        )
        .unwrap();

    assert_eq!(format!("bootstrap-theme:{}", info(&pagination)), result);
}

#[test]
fn testRenderWithTailwindTheme() {
    let pagination = create_pagination();

    let result = renderer("tailwind_info")
        .render_pagination(
            &pagination,
            &theme("@UXPagination/theme/tailwind.html.twig"),
        )
        .unwrap();

    assert_eq!(format!("tailwind-theme:{}", info(&pagination)), result);
}

#[test]
fn testRenderWithCustomTheme() {
    let pagination = create_pagination();

    let result = renderer("custom_info")
        .render_pagination(&pagination, &theme("custom/pagination.html.twig"))
        .unwrap();

    assert_eq!(format!("custom-theme:{}", info(&pagination)), result);
}

#[test]
fn testRootLevelTwigPathIsPreserved() {
    let pagination = create_pagination();

    let result = renderer("root_info")
        .render_pagination(&pagination, &theme("pagination.html.twig"))
        .unwrap();

    assert_eq!(format!("root-theme:{}", info(&pagination)), result);
}

#[test]
fn testExplicitThemeMustNotBeEmpty() {
    let result = renderer("empty").render_pagination(&create_pagination(), &theme("  "));

    assert_error(
        result,
        INVALID_ARGUMENT,
        "The \"theme\" argument must be a non-empty string or null.",
    );
}

#[test]
fn testConfiguredDefaultThemeMustNotBeEmpty() {
    let result = renderer_with_default("empty", "")
        .render_pagination(&create_pagination(), &RenderOptions::default());

    assert_error(
        result,
        INVALID_ARGUMENT,
        "The \"theme\" argument must be a non-empty string or null.",
    );
}

#[test]
fn testRenderPassesOptionsAsThemeVariables() {
    let result = renderer("theme_variables")
        .render_pagination(
            &create_pagination(),
            &RenderOptions {
                attributes: array(&[("class", Value::from("my-nav"))]),
                show_info: false,
                ..RenderOptions::default()
            },
        )
        .unwrap();

    assert_eq!("info-off:my-nav:snake-case", result);
}

#[test]
fn testEmptyLinkAttributesDoNotTraverseNumberedLinks() {
    // The stub's getPages() panics: it is never called.
    let pagination = StubPagination {
        numbered: true,
        has_next: false,
    }
    .value();

    let result = renderer("link_counts")
        .render_pagination(&pagination, &RenderOptions::default())
        .unwrap();

    assert_eq!("0:0:0", result);
}

#[test]
fn testRenderWithConfiguredDefaultTheme() {
    let result = renderer_with_default(
        "default_bootstrap",
        "@UXPagination/theme/bootstrap.html.twig",
    )
    .render_pagination(&create_pagination(), &RenderOptions::default())
    .unwrap();

    assert_eq!("bootstrap-theme", result);
}

#[test]
fn testExplicitThemeOverridesConfiguredDefault() {
    let result = renderer_with_default(
        "bootstrap_tailwind",
        "@UXPagination/theme/bootstrap.html.twig",
    )
    .render_pagination(
        &create_pagination(),
        &theme("@UXPagination/theme/tailwind.html.twig"),
    )
    .unwrap();

    assert_eq!("tailwind-theme", result);
}

#[test]
fn testRenderCursorPaginationUsesDefaultTheme() {
    let result = renderer("numbered")
        .render_pagination(&create_cursor_pagination(), &RenderOptions::default())
        .unwrap();

    assert_eq!("default-theme:plain", result);
}

#[test]
fn testBootstrapThemeSupportsCursorPagination() {
    let result = renderer("bootstrap_numbered")
        .render_pagination(
            &create_cursor_pagination(),
            &theme("@UXPagination/theme/bootstrap.html.twig"),
        )
        .unwrap();

    assert_eq!("bootstrap-theme:plain", result);
}

#[test]
fn testBuiltInThemeSupportsThirdPartyPaginationContract() {
    let pagination = StubPagination::default().value();

    let result = renderer("tailwind_numbered")
        .render_pagination(
            &pagination,
            &theme("@UXPagination/theme/tailwind.html.twig"),
        )
        .unwrap();

    assert_eq!("tailwind-theme:plain", result);
}

#[test]
fn testCursorPaginationUsesConfiguredCustomTemplate() {
    let result = renderer_with_default("app_custom", "app/pagination.html.twig")
        .render_pagination(&create_cursor_pagination(), &RenderOptions::default())
        .unwrap();

    assert_eq!("custom-cursor-theme", result);
}

#[test]
fn testThemeRendersLikeAnOrdinaryTwigTemplate() {
    let renderer = renderer("blocks");
    let pagination = create_pagination();

    assert_eq!(
        "probe-blockLEAK",
        renderer
            .render_pagination(&pagination, &theme("block.html.twig"))
            .unwrap()
    );
    assert_eq!(
        "standalone-body",
        renderer
            .render_pagination(&pagination, &theme("standalone.html.twig"))
            .unwrap()
    );
}

#[test]
fn testRenderResolvesLinkAttributeClosureWithNavigationContext() {
    let pagination = numbered(50, 2, 10);

    let html = renderer("link_pages")
        .render_pagination(
            &pagination,
            &link_attributes(link_closure("data-page", "page")),
        )
        .unwrap();

    assert_eq!("1:3:3", html);
}

#[test]
fn testRenderRejectsInvalidAttributeName() {
    let result = renderer("empty").render_pagination(
        &create_pagination(),
        &RenderOptions {
            attributes: array(&[("onload x", Value::from("alert(1)"))]),
            ..RenderOptions::default()
        },
    );

    assert_error(result, INVALID_ARGUMENT, "Invalid attribute name");
}

#[test]
fn testRenderRejectsNonScalarAttributeValue() {
    let result = renderer("empty").render_pagination(
        &create_pagination(),
        &RenderOptions {
            attributes: array(&[("data-context", list([]))]),
            ..RenderOptions::default()
        },
    );

    assert_error(result, INVALID_ARGUMENT, "not scalar or Stringable");
}

#[test]
fn testRenderRejectsNonStringClass() {
    let result = renderer("empty").render_pagination(
        &create_pagination(),
        &RenderOptions {
            attributes: array(&[("CLASS", Value::Bool(true))]),
            ..RenderOptions::default()
        },
    );

    assert_error(result, INVALID_ARGUMENT, "Invalid \"class\" value");
}

#[test]
fn testRenderRejectsHrefOverrideFromLinkAttributes() {
    let result = renderer("empty").render_pagination(
        &create_pagination(),
        &link_attributes(assoc(&[("href", Value::from("javascript:alert(1)"))])),
    );

    assert_error(result, INVALID_ARGUMENT, "cannot override the \"href\"");
}

#[test]
fn testCursorLinkContextContainsTheOpaqueCursor() {
    let html = renderer("cursor_context")
        .render_pagination(
            &create_cursor_pagination(),
            &link_attributes(link_closure("data-cursor", "cursor")),
        )
        .unwrap();

    assert_eq!("opaque-cursor", html);
}

#[test]
fn testLinkContextRejectsAnInconsistentPaginationResult() {
    let pagination = StubPagination {
        numbered: false,
        has_next: true,
    }
    .value();

    let result = renderer("empty")
        .render_pagination(&pagination, &link_attributes(Closure::object(|_| list([]))));

    assert_error(
        result,
        INVALID_ARGUMENT,
        "reports a \"next\" link without a URL",
    );
}

#[test]
fn testRenderRejectsInvalidClosureReturnValue() {
    let result = renderer("empty").render_pagination(
        &create_pagination(),
        &link_attributes(Closure::object(|_| Value::from("invalid"))),
    );

    assert_error(result, INVALID_ARGUMENT, "callable must return an array");
}
