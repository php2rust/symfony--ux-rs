//! Port of tests/DependencyInjection/CursorSecretLifecycleTest.php.
//!
//! Upstream: symfony/ux-pagination tests/DependencyInjection/CursorSecretLifecycleTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::ContainerBuilder;
use symfony_ux_pagination::cursor::cursor_codec::CURSOR_CODEC_INTERFACE;
use symfony_ux_pagination::exception::RUNTIME_EXCEPTION;
use symfony_ux_pagination::pagination_interface::{
    CursorPaginationInterface as _, PaginationInterface as _,
};
use symfony_ux_pagination::paginator::PAGINATOR_INTERFACE;

use crate::dependency_injection::support::{
    bare_container, build, compile, get_extension, make_alias_public, paginator,
};
use crate::support::{assert_error, assoc, column, list, range};

/// The message of a missing secret.
const MISSING_SECRET: &str = "non-empty \"ux_pagination.cursor.secret\" or \"kernel.secret\"";

/// `loadContainer($kernelSecret, $cursorSecret)`.
fn load_container(kernel_secret: Option<&str>, cursor_secret: Option<&str>) -> ContainerBuilder {
    let mut container = bare_container(|_| {});
    container
        .set_parameter("kernel.bundles", Value::Array(PhpArray::new()))
        .unwrap();
    if let Some(kernel_secret) = kernel_secret {
        container
            .set_parameter("kernel.secret", Value::from(kernel_secret))
            .unwrap();
    }

    build(&mut container);
    let config = cursor_secret.map_or_else(Vec::new, |secret| {
        vec![Value::from(
            php_array!["cursor" => php_array!["secret" => secret]],
        )]
    });
    get_extension().load(&config, &mut container).unwrap();
    make_alias_public(&container, PAGINATOR_INTERFACE);

    container
}

/// `cursorSource()`.
fn cursor_source() -> Value {
    list((1..=6).map(|id| {
        assoc(&[
            ("id", Value::from(id)),
            ("name", Value::from(format!("Event {id}"))),
        ])
    }))
}

#[test]
fn testCursorCodecUsesAnInterfaceBasedLazyProxy() {
    let container = load_container(None, None);
    let definition = container
        .get_definition("ux_pagination.cursor_codec")
        .unwrap();

    assert!(definition.is_lazy());
    assert!(
        Value::Array(php_array![
            php_array!["interface" => CURSOR_CODEC_INTERFACE]
        ])
        .identical(&Value::Array(definition.tag("proxy")))
    );
}

#[test]
fn testOffsetPaginationWorksWithoutAnySigningSecret() {
    let container = compile(load_container(None, None));
    let paginator = paginator(&container, PAGINATOR_INTERFACE);

    let pagination = paginator.paginate(range(1, 5), Some(2), Some(2)).unwrap();

    assert_eq!(
        vec![Value::from(3), Value::from(4)],
        pagination.get_items().unwrap()
    );
}

#[test]
fn testMissingSecretFailsOnlyWhenCursorSigningIsNeeded() {
    let container = compile(load_container(None, None));
    let paginator = paginator(&container, PAGINATOR_INTERFACE);

    let pagination = paginator
        .cursor(cursor_source())
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .per_page(2)
        .unwrap()
        .context("events")
        .unwrap()
        .paginate()
        .unwrap();

    assert_error(pagination.get_items(), RUNTIME_EXCEPTION, MISSING_SECRET);
}

#[test]
fn testMissingSecretIsNotReportedAsAnInvalidClientCursor() {
    let container = compile(load_container(None, None));
    let paginator = paginator(&container, PAGINATOR_INTERFACE);

    let builder = paginator
        .cursor(cursor_source())
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .cursor(Some("opaque-client-value"))
        .per_page(2)
        .unwrap()
        .context("events")
        .unwrap();

    assert_error(builder.paginate(), RUNTIME_EXCEPTION, MISSING_SECRET);
}

/// The next cursor of the first page, with `$first`'s secrets, then the
/// ids of the page it points to, with `$second`'s.
fn second_page(
    first: (Option<&str>, Option<&str>),
    second: (Option<&str>, Option<&str>),
) -> Vec<Value> {
    let first_container = compile(load_container(first.0, first.1));
    let first_paginator = paginator(&first_container, PAGINATOR_INTERFACE);
    let first_page = first_paginator
        .cursor(cursor_source())
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .per_page(2)
        .unwrap()
        .context("events")
        .unwrap()
        .paginate()
        .unwrap();
    let cursor = first_page.get_next_cursor().unwrap();
    let cursor = cursor.expect("a next cursor");

    let second_container = compile(load_container(second.0, second.1));
    let second_paginator = paginator(&second_container, PAGINATOR_INTERFACE);
    let second_page = second_paginator
        .cursor(cursor_source())
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .cursor(Some(&cursor))
        .per_page(2)
        .unwrap()
        .context("events")
        .unwrap()
        .paginate()
        .unwrap();

    column(&second_page.get_items().unwrap(), "id")
}

#[test]
fn testKernelSecretIsUsedAsTheDefaultCursorSecret() {
    let ids = second_page(
        (Some("shared-kernel-secret"), None),
        (Some("shared-kernel-secret"), None),
    );

    assert_eq!(vec![Value::from(3), Value::from(4)], ids);
}

#[test]
fn testDedicatedCursorSecretOverridesKernelSecret() {
    let ids = second_page(
        (Some("first-kernel-secret"), Some("dedicated-cursor-secret")),
        (
            Some("another-kernel-secret"),
            Some("dedicated-cursor-secret"),
        ),
    );

    assert_eq!(vec![Value::from(3), Value::from(4)], ids);
}
