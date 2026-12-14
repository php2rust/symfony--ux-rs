//! Port of tests/Test/PaginatorFactoryTest.php.
//!
//! Upstream: symfony/ux-pagination tests/Test/PaginatorFactoryTest.php

use php_value::{PhpArray, Value};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_ux_pagination::cursor::CursorCodec;
use symfony_ux_pagination::exception::Error;
use symfony_ux_pagination::test::{PaginatorFactory, PaginatorFactoryArgs};
use symfony_ux_pagination::{
    CursorPagination, CursorPaginationInterface, NumberedPaginationInterface, PaginationInterface,
    Paginator,
};

use crate::support::{
    assert_error, assoc, column, create, ints, list, range, stack, url_generator, with_route,
};

/// `PaginatorFactory::create(...)`.
fn factory(args: PaginatorFactoryArgs) -> Paginator {
    PaginatorFactory::create(args).unwrap()
}

/// `cursorSource()`.
fn cursor_source() -> Value {
    list((1..=6).map(|id| {
        assoc(&[
            ("id", Value::Int(id)),
            ("name", Value::from(format!("Event {id}").as_str())),
        ])
    }))
}

/// `PaginatorFactory::create(request: Request::create($uri), ...)`.
fn for_request(uri: &str, cursor_param: &str) -> PaginatorFactoryArgs {
    PaginatorFactoryArgs {
        request: Some(create(uri)),
        default_cursor_param: cursor_param.to_owned(),
        ..PaginatorFactoryArgs::default()
    }
}

/// `->cursor($source)->orderBy('id', 'ASC')->perPage(2)->context('events')->paginate()`.
fn events(paginator: &Paginator) -> CursorPagination {
    paginator
        .cursor(cursor_source())
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .per_page(2)
        .unwrap()
        .context("events")
        .unwrap()
        .paginate()
        .unwrap()
}

#[test]
fn testCursorSecretIsMarkedAsSensitive() {
    // `#[\SensitiveParameter]`: the secret never shows in debug output.
    let args = PaginatorFactoryArgs {
        cursor_secret: "a-very-secret-value".to_owned(),
        ..PaginatorFactoryArgs::default()
    };
    assert!(!format!("{args:?}").contains("a-very-secret-value"));
    let codec = CursorCodec::new("a-very-secret-value").unwrap();
    assert!(!format!("{codec:?}").contains("a-very-secret-value"));
}

#[test]
fn testCreatesDeterministicOffsetPagination() {
    let paginator = factory(PaginatorFactoryArgs {
        default_per_page: 2,
        ..PaginatorFactoryArgs::default()
    });

    let pagination = paginator.paginate(range(1, 5), Some(2), None).unwrap();

    assert_eq!(ints(&[3, 4]), pagination.get_items().unwrap());
    assert_eq!(2, pagination.get_current_page());
    assert_eq!(2, pagination.get_items_per_page());
    assert_eq!(Some(5), pagination.get_total_items().unwrap());
    assert_eq!(
        Some("/?page=3".to_owned()),
        pagination.get_next_url().unwrap()
    );
    assert_eq!(Some("/".to_owned()), pagination.get_previous_url().unwrap());
}

#[test]
fn testUsesARequestForPageResolutionAndRealisticUrls() {
    let paginator = factory(PaginatorFactoryArgs {
        request: Some(create(
            "https://example.test/products?category=books&page=2",
        )),
        default_per_page: 2,
        ..PaginatorFactoryArgs::default()
    });

    let pagination = paginator.paginate(range(1, 6), None, None).unwrap();

    assert_eq!(ints(&[3, 4]), pagination.get_items().unwrap());
    assert_eq!(
        Some("/products?category=books".to_owned()),
        pagination.get_previous_url().unwrap()
    );
    assert_eq!(
        Some("/products?category=books&page=3".to_owned()),
        pagination.get_next_url().unwrap()
    );
    assert_eq!(
        "https://example.test/products?category=books&page=3",
        pagination.get_absolute_url(3).unwrap()
    );
}

#[test]
fn testUsesAProvidedRequestStackAndCustomParameterNames() {
    let paginator = factory(PaginatorFactoryArgs {
        request_stack: Some(stack(create("/catalog?filter=active&offset=2"))),
        default_per_page: 2,
        default_page_param: "offset".to_owned(),
        default_cursor_param: "after".to_owned(),
        ..PaginatorFactoryArgs::default()
    });

    let pagination = paginator.paginate(range(1, 6), None, None).unwrap();

    assert_eq!(ints(&[3, 4]), pagination.get_items().unwrap());
    assert_eq!(
        Some("/catalog?filter=active&offset=3".to_owned()),
        pagination.get_next_url().unwrap()
    );
}

#[test]
fn testExplicitRequestBecomesCurrentOnAProvidedStack() {
    let request_stack: RequestStack = stack(create("/old?page=3"));

    let paginator = factory(PaginatorFactoryArgs {
        request: Some(create("/new?page=2")),
        request_stack: Some(request_stack.clone()),
        default_per_page: 2,
        ..PaginatorFactoryArgs::default()
    });

    let pagination = paginator.paginate(range(1, 6), None, None).unwrap();

    assert_eq!(ints(&[3, 4]), pagination.get_items().unwrap());
    assert_eq!(
        Some("/new?page=3".to_owned()),
        pagination.get_next_url().unwrap()
    );
    let uri = request_stack
        .get_current_request()
        .map(|request| request.with_mut(|request| request.get_request_uri().unwrap()));
    assert_eq!(
        Some("/new?page=2".to_owned()),
        uri.map(|uri| uri.to_string_lossy().into_owned())
    );
}

#[test]
fn testUsesARealUrlGeneratorForRoutes() {
    let mut params = PhpArray::new();
    params.insert("section", Value::from("books"));
    let request = with_route(
        create("/catalog/books?filter=active"),
        "product_list",
        params,
    );

    let paginator = factory(PaginatorFactoryArgs {
        request: Some(request),
        url_generator: Some(url_generator("product_list", "/catalog/{section}")),
        default_per_page: 2,
        ..PaginatorFactoryArgs::default()
    });

    let pagination = paginator.paginate(range(1, 6), None, None).unwrap();

    assert_eq!(
        Some("/catalog/books?filter=active&page=2".to_owned()),
        pagination.get_next_url().unwrap()
    );
}

#[test]
fn testForwardsTheMaximumOffsetGuard() {
    let paginator = factory(PaginatorFactoryArgs {
        default_per_page: 2,
        default_max_offset: 1,
        ..PaginatorFactoryArgs::default()
    });

    let result = paginator.paginate(range(1, 6), Some(2), None);

    assert!(matches!(result, Err(Error::OffsetLimitExceeded { .. })));
}

#[test]
fn testSignedCursorUrlsRoundTripForwardAndBackward() {
    let first = events(&factory(for_request("/events?type=release", "cursor")));

    assert_eq!(ints(&[1, 2]), column(&first.get_items().unwrap(), "id"));
    let next_url = first.get_next_url().unwrap().unwrap();

    let same_first_page = events(&factory(for_request("/events?type=release", "cursor")));
    assert_eq!(
        first.get_next_cursor().unwrap(),
        same_first_page.get_next_cursor().unwrap()
    );

    let second = events(&factory(for_request(
        &format!("https://example.test{next_url}"),
        "cursor",
    )));

    assert_eq!(ints(&[3, 4]), column(&second.get_items().unwrap(), "id"));
    let previous_url = second.get_previous_url().unwrap().unwrap();
    assert!(previous_url.starts_with("/events?type=release&cursor="));

    let again = events(&factory(for_request(
        &format!("https://example.test{previous_url}"),
        "cursor",
    )));

    assert_eq!(ints(&[1, 2]), column(&again.get_items().unwrap(), "id"));
}

#[test]
fn testUsesACustomCursorParameterInRequestsAndUrls() {
    let first = events(&factory(for_request("/events?type=release", "after")));

    let next_url = first.get_next_url().unwrap().unwrap();
    assert!(next_url.contains("after="));
    assert!(!next_url.contains("cursor="));

    let second = events(&factory(for_request(
        &format!("https://example.test{next_url}"),
        "after",
    )));

    assert_eq!(ints(&[3, 4]), column(&second.get_items().unwrap(), "id"));
}

#[test]
fn testCursorSecretCanBeOverridden() {
    let first = events(&factory(PaginatorFactoryArgs {
        cursor_secret: "first-test-secret".to_owned(),
        ..PaginatorFactoryArgs::default()
    }));
    let cursor = first.get_next_cursor().unwrap().unwrap();

    let builder = factory(PaginatorFactoryArgs {
        cursor_secret: "another-test-secret".to_owned(),
        ..PaginatorFactoryArgs::default()
    })
    .cursor(cursor_source())
    .unwrap()
    .order_by(&["id"], "ASC")
    .unwrap()
    .cursor(Some(&cursor))
    .per_page(2)
    .unwrap()
    .context("events")
    .unwrap();

    assert_error(
        builder.paginate(),
        "Symfony\\UX\\Pagination\\Exception\\InvalidCursorException",
        "Invalid cursor signature.",
    );
}
