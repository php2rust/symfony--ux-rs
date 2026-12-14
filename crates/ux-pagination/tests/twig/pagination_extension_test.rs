//! Port of tests/Twig/PaginationExtensionTest.php.
//!
//! Upstream: symfony/ux-pagination tests/Twig/PaginationExtensionTest.php

use php_value::object::Closure;
use php_value::{PhpArray, Value};
use symfony_ux_pagination::twig::{PaginationExtension, PaginationRenderer, RenderOptions};

use crate::support::{assert_error, assoc};
use crate::twig::support::{create_twig, info, numbered};

/// `new PaginationExtension(new PaginationRenderer($this->createTwig($templates)))`.
fn extension(set: &str) -> PaginationExtension {
    PaginationExtension::new(PaginationRenderer::new(create_twig(set), None))
}

/// `createPagination()`: page 1 of `range(1, 100)` by 10 under `/items`.
fn create_pagination() -> Value {
    numbered(100, 1, 10)
}

/// The `render()` arguments.
fn args(entries: &[(&str, Value)]) -> PhpArray {
    let Value::Array(args) = assoc(entries) else {
        unreachable!("assoc() is an array");
    };
    args
}

const INVALID_ARGUMENT: &str = "Symfony\\UX\\Pagination\\Exception\\InvalidArgumentException";

#[test]
fn testRenderPaginationUsesDefaultTheme() {
    let pagination = create_pagination();

    let extension = extension("info");

    assert_eq!(
        format!("default-theme:{}", info(&pagination)),
        extension
            .render_pagination(&pagination, &RenderOptions::default())
            .unwrap()
    );
}

#[test]
fn testRenderPaginationPassesExplicitArgumentsToTheme() {
    let pagination = create_pagination();

    let extension = extension("bootstrap_arguments");

    let result = extension
        .render_pagination(
            &pagination,
            &RenderOptions {
                attributes: args(&[("class", Value::from("my-nav"))]),
                theme: Some("@UXPagination/theme/bootstrap.html.twig".to_owned()),
                show_info: false,
                ..RenderOptions::default()
            },
        )
        .unwrap();

    assert_eq!("bootstrap-theme:info-off:my-nav", result);
}

#[test]
fn testRenderDispatchesToRenderPagination() {
    let extension = extension("tailwind_leak");

    let result = extension
        .render(&args(&[
            ("pagination", create_pagination()),
            (
                "theme",
                Value::from("@UXPagination/theme/tailwind.html.twig"),
            ),
        ]))
        .unwrap();

    assert_eq!("tailwind-theme:no-theme", result);
}

#[test]
fn testRenderRequiresPaginationArgument() {
    assert_error(
        extension("empty").render(&PhpArray::new()),
        INVALID_ARGUMENT,
        "The \"pagination\" argument must be a PaginationInterface instance.",
    );
}

#[test]
fn testRenderRejectsInvalidTheme() {
    let result = extension("empty").render(&args(&[
        ("pagination", create_pagination()),
        ("theme", Value::Bool(false)),
    ]));

    assert_error(result, INVALID_ARGUMENT, "theme");
}

#[test]
fn testRenderRejectsEmptyTheme() {
    let result = extension("empty").render(&args(&[
        ("pagination", create_pagination()),
        ("theme", Value::from("")),
    ]));

    assert_error(
        result,
        INVALID_ARGUMENT,
        "The \"theme\" argument must be a non-empty string or null.",
    );
}

#[test]
fn testRenderRejectsInvalidShowInfo() {
    let result = extension("empty").render(&args(&[
        ("pagination", create_pagination()),
        ("showInfo", Value::from("yes")),
    ]));

    assert_error(result, INVALID_ARGUMENT, "showInfo");
}

#[test]
fn testRenderAcceptsAttributeGroups() {
    let pagination = create_pagination();
    let link_attributes = Closure::object(|arguments| {
        let page = match arguments.first() {
            Some(Value::Array(link)) => link.get(&"page".into()).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        };
        assoc(&[("data-page", page)])
    });

    let result = extension("attribute_groups")
        .render(&args(&[
            ("pagination", pagination),
            ("attributes", assoc(&[("id", Value::from("product-pages"))])),
            ("class", Value::from("product-pagination")),
            (
                "navigationAttributes",
                assoc(&[("class", Value::from("controls"))]),
            ),
            ("linkAttributes", link_attributes),
        ]))
        .unwrap();

    assert_eq!("product-pages:product-pagination:controls:2", result);
}

#[test]
fn testRenderRejectsInvalidLinkAttributes() {
    let result = extension("empty").render(&args(&[
        ("pagination", create_pagination()),
        ("linkAttributes", Value::from("unsafe")),
    ]));

    assert_error(result, INVALID_ARGUMENT, "linkAttributes");
}

#[test]
fn testRenderRejectsInvalidRootAttributes() {
    let result = extension("empty").render(&args(&[
        ("pagination", create_pagination()),
        ("attributes", Value::from("invalid")),
    ]));

    assert_error(
        result,
        INVALID_ARGUMENT,
        "\"attributes\" argument must be an array",
    );
}

#[test]
fn testRenderRejectsInvalidNavigationAttributes() {
    let result = extension("empty").render(&args(&[
        ("pagination", create_pagination()),
        ("navigationAttributes", Value::from("invalid")),
    ]));

    assert_error(
        result,
        INVALID_ARGUMENT,
        "\"navigationAttributes\" argument must be an array",
    );
}
