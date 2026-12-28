//! Port of tests/PaginationUrlGeneratorTest.php.
//!
//! Upstream: symfony/ux-pagination tests/PaginationUrlGeneratorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the paginator shares its URL generator (Arc)"
)]

use std::sync::Arc;

use php_value::url::parse_url;
use php_value::vars::parse_str;
use php_value::{PhpArray, PhpString, php_array};
use symfony_routing::exception::{Class as RoutingClass, Error as RoutingError};
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::{
    ConfigurableRequirementsInterface as _, ReferenceType, UrlGenerator,
};
use symfony_ux_pagination::navigation::pagination_url_generator::{
    PaginationUrlGenerator, UrlGeneratorArgs,
};

use crate::support::{
    MockUrlGenerator, assert_same, create, request, stack, url_generator, with_route,
};

/// `new PaginationUrlGenerator(basePath: '/items')`.
fn items() -> PaginationUrlGenerator {
    PaginationUrlGenerator::with_base_path("/items")
}

/// `new PaginationUrlGenerator(...)` with these arguments.
fn generator(args: UrlGeneratorArgs) -> PaginationUrlGenerator {
    PaginationUrlGenerator::new(args)
}

#[test]
fn testParameterNamesCanBeConfiguredImmutably() {
    let generator = items();
    let configured = generator
        .with_query_parameter("p")
        .unwrap()
        .with_cursor_parameter("after")
        .unwrap();

    assert_eq!("page", generator.get_query_parameter_name());
    assert_eq!("cursor", generator.get_cursor_parameter_name());
    assert_eq!("p", configured.get_query_parameter_name());
    assert_eq!("after", configured.get_cursor_parameter_name());
    assert_eq!("/items?p=2", configured.get_url(2).unwrap());
    assert_eq!(
        "/items?after=opaque",
        configured.get_cursor_url("opaque").unwrap()
    );
}

#[test]
fn testEmptyParameterAndRouteNamesAreRejected() {
    let generator = PaginationUrlGenerator::default();

    for error in [
        generator.with_query_parameter("").unwrap_err(),
        generator.with_cursor_parameter("").unwrap_err(),
        generator.with_route("", PhpArray::new()).unwrap_err(),
    ] {
        assert!(error.is_instance_of("InvalidArgumentException"));
        assert!(error.message().contains("must not be empty"));
    }
}

#[test]
fn testEmptyExcludedQueryParameterIsRejected() {
    let error = PaginationUrlGenerator::default()
        .without_query_parameters(&[""])
        .unwrap_err();

    assert!(error.is_instance_of("InvalidArgumentException"));
    assert!(error.message().contains("must not be empty"));
}

#[test]
fn testWithRouteReplacesPathConfiguration() {
    let url_generator = MockUrlGenerator::expecting_reference(
        "catalog",
        php_array!["category" => "books", "page" => 2],
        Some(ReferenceType::AbsolutePath),
        "/catalog/books?page=2",
    );

    let url = generator(UrlGeneratorArgs {
        base_path: Some("/old".to_owned()),
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    })
    .with_route("catalog", php_array!["category" => "books"])
    .unwrap()
    .get_url(2)
    .unwrap();

    assert_eq!("/catalog/books?page=2", url);
    url_generator.assert_called(1);
}

#[test]
fn testUrlWithBasePath() {
    let recipe = items();

    assert_eq!("/items", recipe.get_url(1).unwrap());
    assert_eq!("/items?page=2", recipe.get_url(2).unwrap());
    assert_eq!("/items?page=10", recipe.get_url(10).unwrap());
}

#[test]
fn testPageUrlsRejectNonPositivePages() {
    let generator = items();

    for error in [
        generator.get_url(0).unwrap_err(),
        generator.get_absolute_url(-1).unwrap_err(),
    ] {
        assert!(error.is_instance_of("InvalidArgumentException"));
        assert!(error.message().contains("greater than or equal to 1"));
    }
}

#[test]
fn testUrlOmitsPageParamForFirstPage() {
    assert!(!items().get_url(1).unwrap().contains("page="));
}

#[test]
fn testWithQueryParameters() {
    let url = items()
        .with_query_parameters(&php_array!["sort" => "name", "filter" => "active"])
        .get_url(2)
        .unwrap();

    assert!(url.contains("sort=name"));
    assert!(url.contains("filter=active"));
    assert!(url.contains("page=2"));
}

#[test]
fn testWithQueryParametersImmutability() {
    let recipe = items();
    let with_query_parameters = recipe.with_query_parameters(&php_array!["sort" => "name"]);

    assert!(!recipe.get_url(2).unwrap().contains("sort="));
    assert!(
        with_query_parameters
            .get_url(2)
            .unwrap()
            .contains("sort=name")
    );
}

#[test]
fn testWithFragment() {
    assert!(
        items()
            .with_fragment("results")
            .get_url(2)
            .unwrap()
            .contains("#results")
    );
}

#[test]
fn testWithFragmentImmutability() {
    let recipe = items();
    let with_fragment = recipe.with_fragment("results");

    assert!(!recipe.get_url(2).unwrap().contains('#'));
    assert!(with_fragment.get_url(2).unwrap().contains("#results"));
}

#[test]
fn testWithPath() {
    let recipe = PaginationUrlGenerator::with_base_path("/old-path");

    assert!(
        recipe
            .with_path("/new-path")
            .get_url(2)
            .unwrap()
            .contains("/new-path")
    );
}

#[test]
fn testWithQueryString() {
    let recipe = generator(UrlGeneratorArgs {
        base_path: Some("/items".to_owned()),
        request_stack: Some(stack(request(php_array!["existing" => "param"]))),
        ..UrlGeneratorArgs::default()
    });

    let url = recipe.with_query_string().get_url(2).unwrap();

    assert!(url.contains("existing=param"));
    assert!(url.contains("page=2"));
}

#[test]
fn testPreservesQueryStringByDefault() {
    let request_stack = stack(request(php_array![
        "q" => "phone",
        "sort" => "price",
        "filter" => php_array!["color" => php_array!["red"]],
        "page" => "2",
    ]));

    let url = generator(UrlGeneratorArgs {
        base_path: Some("/items".to_owned()),
        request_stack: Some(request_stack),
        ..UrlGeneratorArgs::default()
    })
    .get_url(3)
    .unwrap();
    let query = parse_url(url.as_bytes())
        .and_then(|url| url.query)
        .unwrap_or_default();

    assert_same(
        &php_array![
            "q" => "phone",
            "sort" => "price",
            "filter" => php_array!["color" => php_array!["red"]],
            "page" => "3",
        ],
        &parse_str(&query),
    );
}

#[test]
fn testOffsetUrlDropsAnExistingCursorParameter() {
    let url = generator(UrlGeneratorArgs {
        base_path: Some("/items".to_owned()),
        request_stack: Some(stack(request(
            php_array!["cursor" => "old", "q" => "phone"],
        ))),
        ..UrlGeneratorArgs::default()
    })
    .get_url(2)
    .unwrap();

    assert_eq!("/items?q=phone&page=2", url);
}

#[test]
fn testWithoutQueryStringDiscardsRequestParameters() {
    let url = generator(UrlGeneratorArgs {
        base_path: Some("/items".to_owned()),
        request_stack: Some(stack(request(php_array!["q" => "phone"]))),
        ..UrlGeneratorArgs::default()
    })
    .without_query_string()
    .with_query_parameters(&php_array!["sort" => "name"])
    .get_url(2)
    .unwrap();

    assert_eq!("/items?sort=name&page=2", url);
}

#[test]
fn testWithoutQueryParametersRemovesSelectedParametersBeforeExplicitParameters() {
    let url = generator(UrlGeneratorArgs {
        base_path: Some("/items".to_owned()),
        request_stack: Some(stack(request(
            php_array!["debug" => "1", "token" => "secret", "sort" => "price"],
        ))),
        ..UrlGeneratorArgs::default()
    })
    .without_query_parameters(&["debug", "token"])
    .unwrap()
    .with_query_parameters(&php_array!["sort" => "name"])
    .get_url(2)
    .unwrap();

    assert_eq!("/items?sort=name&page=2", url);
}

#[test]
fn testWithQueryStringExcludesPageParam() {
    let recipe = generator(UrlGeneratorArgs {
        base_path: Some("/items".to_owned()),
        request_stack: Some(stack(request(php_array!["page" => "5", "sort" => "name"]))),
        ..UrlGeneratorArgs::default()
    });

    let url = recipe.with_query_string().get_url(2).unwrap();

    assert!(url.contains("sort=name"));
    assert!(url.contains("page=2"));
    assert!(!url.contains("page=5"));
}

#[test]
fn testCursorUrl() {
    let url = items().get_cursor_url("abc123").unwrap();

    assert!(url.contains("cursor=abc123"));
    assert!(!url.contains("page="));
}

#[test]
fn testCursorUrlRejectsAnEmptyCursor() {
    let error = items().get_cursor_url("").unwrap_err();

    assert!(error.is_instance_of("InvalidArgumentException"));
    assert!(error.message().contains("Cursor value must not be empty"));
}

#[test]
fn testCursorUrlWithFragment() {
    let url = items()
        .with_fragment("results")
        .get_cursor_url("abc123")
        .unwrap();

    assert!(url.contains("cursor=abc123"));
    assert!(url.contains("#results"));
}

#[test]
fn testCustomQueryParam() {
    let recipe = generator(UrlGeneratorArgs {
        query_param: Some("p".to_owned()),
        base_path: Some("/items".to_owned()),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!("/items?p=2", recipe.get_url(2).unwrap());
    assert!(!recipe.get_url(2).unwrap().contains("page="));
}

#[test]
fn testUrlWithRouteAndGenerator() {
    let url_generator = MockUrlGenerator::expecting(
        "app_items",
        php_array!["page" => 2, "category" => "books"],
        "/items/books?page=2",
    );
    let recipe = generator(UrlGeneratorArgs {
        route: Some("app_items".to_owned()),
        route_params: php_array!["category" => "books"],
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!("/items/books?page=2", recipe.get_url(2).unwrap());
    url_generator.assert_called(1);
}

#[test]
fn testUrlWithRouteOmitsPageOneFromParams() {
    let url_generator = MockUrlGenerator::expecting(
        "app_items",
        php_array!["category" => "books"],
        "/items/books",
    );
    let recipe = generator(UrlGeneratorArgs {
        route: Some("app_items".to_owned()),
        route_params: php_array!["category" => "books"],
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!("/items/books", recipe.get_url(1).unwrap());
    url_generator.assert_called(1);
}

#[test]
fn testChainedModifiers() {
    let url = items()
        .with_query_parameters(&php_array!["sort" => "date"])
        .with_fragment("list")
        .get_url(3)
        .unwrap();

    assert!(url.contains("sort=date"));
    assert!(url.contains("page=3"));
    assert!(url.contains("#list"));
}

#[test]
fn testUrlWithNoRequestStackReturnsEmptyPath() {
    assert_eq!(
        "?page=2",
        PaginationUrlGenerator::default().get_url(2).unwrap()
    );
}

#[test]
fn testUrlGeneratorWithoutRequestFallsBackToQueryString() {
    let url_generator = MockUrlGenerator::stub();

    let url = generator(UrlGeneratorArgs {
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    })
    .get_url(2)
    .unwrap();

    assert_eq!("?page=2", url);
}

#[test]
fn testRequestWithoutRouteNameFallsBackToPath() {
    let url_generator = MockUrlGenerator::stub();

    let url = generator(UrlGeneratorArgs {
        request_stack: Some(stack(create("/items"))),
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    })
    .get_url(2)
    .unwrap();

    assert_eq!("/items?page=2", url);
}

#[test]
fn testExposesTheConfiguredRouteName() {
    let recipe = PaginationUrlGenerator::default();

    assert_eq!(None, recipe.get_route_name());
    assert_eq!(
        Some("items_list"),
        recipe
            .with_route("items_list", PhpArray::new())
            .unwrap()
            .get_route_name()
    );
}

#[test]
fn testAutoDetectedRouteReceivesMergedParams() {
    let request = with_route(
        request(PhpArray::new()),
        "app_items",
        php_array!["category" => "books"],
    );
    let url_generator = MockUrlGenerator::expecting(
        "app_items",
        php_array!["category" => "books", "page" => 2],
        "/items/books?page=2",
    );
    let recipe = generator(UrlGeneratorArgs {
        request_stack: Some(stack(request)),
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!("/items/books?page=2", recipe.get_url(2).unwrap());
    url_generator.assert_called(1);
}

#[test]
fn testPreservedQueryParametersCannotOverrideRouteParameters() {
    let request = with_route(
        create("/articles/php?slug=spoofed&filter=recent"),
        "article_show",
        php_array!["slug" => "php"],
    );
    let url_generator = MockUrlGenerator::expecting(
        "article_show",
        php_array!["slug" => "php", "page" => 2, "_query" => php_array!["filter" => "recent"]],
        "/articles/php?filter=recent&page=2",
    );
    let recipe = generator(UrlGeneratorArgs {
        request_stack: Some(stack(request)),
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!(
        "/articles/php?filter=recent&page=2",
        recipe.get_url(2).unwrap()
    );
    url_generator.assert_called(1);
}

#[test]
fn testPreservedQueryParametersCannotFillAPlaceholderOfAnotherRoute() {
    let mut catalog = Route::new("/catalog").unwrap();
    catalog
        .set_defaults(&php_array!["domain" => "example.com"])
        .unwrap()
        .set_requirement(b"domain", br"example\.com")
        .unwrap()
        .set_host("shop.{domain}")
        .unwrap();
    let mut routes = RouteCollection::new();
    routes.add("home", Route::new("/").unwrap(), 0);
    routes.add("catalog", catalog, 0);

    let request = with_route(
        create("http://shop.example.com/?domain=other.test&filter=recent"),
        "home",
        PhpArray::new(),
    );
    let mut context = RequestContext::default();
    context.set_host("shop.example.com");
    let mut url_generator = UrlGenerator::new(routes, context, None, None);
    url_generator.set_strict_requirements(None);

    let recipe = generator(UrlGeneratorArgs {
        route: Some("catalog".to_owned()),
        request_stack: Some(stack(request)),
        url_generator: Some(Arc::new(url_generator)),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!(
        "/catalog?page=2&domain=other.test&filter=recent",
        recipe.get_url(2).unwrap()
    );
    assert_eq!(
        "http://shop.example.com/catalog?page=2&domain=other.test&filter=recent",
        recipe.get_absolute_url(2).unwrap()
    );
}

#[test]
fn testPreservedQueryParametersAreNotReadAsSpecialRouteParameters() {
    let request = with_route(
        create("/products?_query[page]=99&_fragment=x&category=toys"),
        "products",
        PhpArray::new(),
    );
    let recipe = generator(UrlGeneratorArgs {
        request_stack: Some(stack(request)),
        url_generator: Some(url_generator("products", "/products")),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!(
        "/products?page=2&_query%5Bpage%5D=99&category=toys",
        recipe.get_url(2).unwrap()
    );
    assert_eq!(
        "/products?cursor=abc&_query%5Bpage%5D=99&category=toys",
        recipe.get_cursor_url("abc").unwrap()
    );
}

#[test]
fn testGetCurrentPathFallsBackToPathInfo() {
    let url = generator(UrlGeneratorArgs {
        request_stack: Some(stack(create("/my-path"))),
        ..UrlGeneratorArgs::default()
    })
    .get_url(2)
    .unwrap();

    assert!(url.contains("/my-path"));
    assert!(url.contains("page=2"));
}

#[test]
fn testCursorUrlWithRoute() {
    let url_generator = MockUrlGenerator::expecting(
        "app_items",
        php_array!["cursor" => "abc123"],
        "/items?cursor=abc123",
    );
    let recipe = generator(UrlGeneratorArgs {
        route: Some("app_items".to_owned()),
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!(
        "/items?cursor=abc123",
        recipe.get_cursor_url("abc123").unwrap()
    );
    url_generator.assert_called(1);
}

#[test]
fn testCursorUrlWithRouteAndFragment() {
    let url_generator = MockUrlGenerator::expecting(
        "app_items",
        php_array!["cursor" => "abc123"],
        "/items?cursor=abc123",
    );
    let recipe = generator(UrlGeneratorArgs {
        route: Some("app_items".to_owned()),
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    });

    let url = recipe
        .with_fragment("results")
        .get_cursor_url("abc123")
        .unwrap();

    assert_eq!("/items?cursor=abc123#results", url);
    url_generator.assert_called(1);
}

#[test]
fn testCursorUrlWithQueryString() {
    let recipe = generator(UrlGeneratorArgs {
        base_path: Some("/items".to_owned()),
        request_stack: Some(stack(request(php_array!["sort" => "name"]))),
        ..UrlGeneratorArgs::default()
    });

    let url = recipe.with_query_string().get_cursor_url("abc123").unwrap();

    assert!(url.contains("sort=name"));
    assert!(url.contains("cursor=abc123"));
}

#[test]
fn testWithQueryStringNoRequest() {
    assert_eq!(
        "/items?page=2",
        items().with_query_string().get_url(2).unwrap()
    );
}

#[test]
fn testCursorUrlWithNoPath() {
    assert_eq!(
        "?cursor=abc123",
        PaginationUrlGenerator::default()
            .get_cursor_url("abc123")
            .unwrap()
    );
}

#[test]
fn testUrlWithRouteAndFragment() {
    let url_generator =
        MockUrlGenerator::expecting("app_items", php_array!["page" => 2], "/items?page=2");
    let recipe = generator(UrlGeneratorArgs {
        route: Some("app_items".to_owned()),
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!(
        "/items?page=2#results",
        recipe.with_fragment("results").get_url(2).unwrap()
    );
    url_generator.assert_called(1);
}

// ── Path-based page parameter tests ──────────────────────

#[test]
fn testAutoDetectedRouteWithPageInPath() {
    let request = with_route(
        request(PhpArray::new()),
        "blog_list",
        php_array!["page" => 2],
    );
    let url_generator =
        MockUrlGenerator::expecting("blog_list", php_array!["page" => 3], "/blog/3");
    let recipe = generator(UrlGeneratorArgs {
        request_stack: Some(stack(request)),
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!("/blog/3", recipe.get_url(3).unwrap());
    url_generator.assert_called(1);
}

#[test]
fn testAutoDetectedRoutePageOneOmitsPageParam() {
    let request = with_route(
        request(PhpArray::new()),
        "blog_list",
        php_array!["page" => 3],
    );
    let url_generator = MockUrlGenerator::expecting("blog_list", PhpArray::new(), "/blog");
    let recipe = generator(UrlGeneratorArgs {
        request_stack: Some(stack(request)),
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    });

    // Page 1 should omit page param entirely, route default handles it
    assert_eq!("/blog", recipe.get_url(1).unwrap());
    url_generator.assert_called(1);
}

#[test]
fn testAutoDetectedRoutePreservesOtherRouteParams() {
    let request = with_route(
        request(PhpArray::new()),
        "category_list",
        php_array!["category" => "php", "page" => 1],
    );
    let url_generator = MockUrlGenerator::expecting(
        "category_list",
        php_array!["category" => "php", "page" => 5],
        "/blog/php/5",
    );
    let recipe = generator(UrlGeneratorArgs {
        request_stack: Some(stack(request)),
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!("/blog/php/5", recipe.get_url(5).unwrap());
    url_generator.assert_called(1);
}

#[test]
fn testCursorUrlWithAutoDetectedRoute() {
    let request = with_route(
        request(PhpArray::new()),
        "item_list",
        php_array!["category" => "books"],
    );
    let url_generator = MockUrlGenerator::expecting(
        "item_list",
        php_array!["category" => "books", "cursor" => "abc123"],
        "/items/books?cursor=abc123",
    );
    let recipe = generator(UrlGeneratorArgs {
        request_stack: Some(stack(request)),
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!(
        "/items/books?cursor=abc123",
        recipe.get_cursor_url("abc123").unwrap()
    );
    url_generator.assert_called(1);
}

#[test]
fn testAbsoluteUrlUsesRequestSchemeAndHost() {
    let recipe = generator(UrlGeneratorArgs {
        request_stack: Some(stack(create("https://example.com/items?page=2"))),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!(
        "https://example.com/items?page=3",
        recipe.get_absolute_url(3).unwrap()
    );
}

#[test]
fn testAbsoluteUrlRequiresRequestOrRouterRoute() {
    let error = items().get_absolute_url(3).unwrap_err();

    assert!(error.is_instance_of("RuntimeException"));
    assert!(
        error
            .message()
            .contains("Cannot generate an absolute pagination URL")
    );
}

#[test]
fn testPageOneFallsBackToExplicitParamWhenRouteRequiresIt() {
    let url_generator = MockUrlGenerator::with_callback(|route, params, _| {
        let Some(page) = params.get(&"page".into()) else {
            return Err(RoutingError::missing_mandatory_parameters(
                route.as_bytes(),
                ["page"],
            ));
        };
        Ok(PhpString::from(format!(
            "/blog/{}",
            page.to_php_string().unwrap().to_string_lossy()
        )))
    });
    let recipe = generator(UrlGeneratorArgs {
        route: Some("blog".to_owned()),
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    });

    assert_eq!("/blog/1", recipe.get_url(1).unwrap());
    url_generator.assert_called(2);
}

#[test]
fn testMissingParamOtherThanPageStillThrows() {
    let url_generator = MockUrlGenerator::with_callback(|_, _, _| {
        Err(RoutingError::missing_mandatory_parameters(
            b"blog",
            ["slug"],
        ))
    });
    let recipe = generator(UrlGeneratorArgs {
        route: Some("blog".to_owned()),
        url_generator: Some(url_generator.shared()),
        ..UrlGeneratorArgs::default()
    });

    let error = recipe.get_url(2).unwrap_err();

    assert!(error.is_instance_of(RoutingClass::MissingMandatoryParameters.name()));
}
