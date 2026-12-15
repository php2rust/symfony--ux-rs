//! Port of tests/LiveComponent/ComponentWithPaginationTraitTest.php.
//!
//! The anonymous classes that use the trait are [`TestComponent`]; the
//! reflection tests read the trait's attributes from
//! [`with_trait_attributes`] on a bare class.
//!
//! Upstream: symfony/ux-pagination tests/LiveComponent/ComponentWithPaginationTraitTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the paginator shares its adapters (Arc)"
)]

use std::sync::Arc;

use php_value::reflection::ClassInfo;
use php_value::{Handle, Key, PhpArray, Value};
use rstest::rstest;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_routing::request_context::RequestContext;
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::UrlGenerator;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs, Writable};
use symfony_ux_live_component::attribute::{LiveComponentClass, MethodAttribute};
use symfony_ux_live_component::metadata::url_mapping::UrlMapping;
use symfony_ux_pagination::adapter::{ArrayPaginationAdapter, SharedAdapter};
use symfony_ux_pagination::exception::INVALID_ARGUMENT_EXCEPTION;
use symfony_ux_pagination::live_component::component_with_pagination_trait::with_trait_attributes;
use symfony_ux_pagination::live_component::{ComponentWithPaginationTrait, PaginationState};
use symfony_ux_pagination::navigation::pagination_url_generator::SharedUrlGenerator;
use symfony_ux_pagination::{
    NumberedPaginationInterface as _, PaginationBuilder, PaginationInterface as _, Paginator,
    PaginatorArgs, Result,
};

use crate::support::{assert_error, assert_same, create, ints, range, url_generator, with_route};

/// An anonymous class that uses the trait: its `createPagination()` is
/// `$this->paginator->query($this->source)`, then `configure`.
struct TestComponent {
    state: PaginationState,
    source: Value,
    paginator: Paginator,
    configure: fn(&PaginationBuilder) -> Result<PaginationBuilder>,
    /// `$createCallCount`.
    create_call_count: i64,
}

impl ComponentWithPaginationTrait for TestComponent {
    fn pagination_state(&self) -> &PaginationState {
        &self.state
    }

    fn pagination_state_mut(&mut self) -> &mut PaginationState {
        &mut self.state
    }

    fn create_pagination(&mut self) -> Result<PaginationBuilder> {
        self.create_call_count += 1;

        (self.configure)(&self.paginator.query(self.source.clone())?)
    }
}

/// `[new ArrayPaginationAdapter()]`.
fn adapters() -> Vec<SharedAdapter> {
    vec![Arc::new(ArrayPaginationAdapter::new())]
}

/// `->perPage(10)`.
fn per_page_10(builder: &PaginationBuilder) -> Result<PaginationBuilder> {
    builder.per_page(10)
}

/// `createComponent($source)`.
fn create_component(source: Value) -> TestComponent {
    TestComponent {
        state: PaginationState::default(),
        source,
        paginator: Paginator::new(PaginatorArgs::new(adapters())),
        configure: per_page_10,
        create_call_count: 0,
    }
}

/// `createRoutedComponent($stack, $urlGenerator)`.
fn create_routed_component(
    stack: &RequestStack,
    url_generator: SharedUrlGenerator,
) -> TestComponent {
    TestComponent {
        state: PaginationState::default(),
        source: range(1, 30),
        paginator: Paginator::new(PaginatorArgs {
            request_stack: Some(stack.clone()),
            url_generator: Some(url_generator),
            ..PaginatorArgs::new(adapters())
        }),
        configure: per_page_10,
        create_call_count: 0,
    }
}

/// `new UrlGenerator(new RouteCollection(), new RequestContext())`.
fn empty_url_generator() -> SharedUrlGenerator {
    Arc::new(UrlGenerator::new(
        RouteCollection::new(),
        RequestContext::default(),
        None,
        None,
    ))
}

/// The trait's attributes, as a class that uses it declares them.
fn trait_class() -> LiveComponentClass {
    with_trait_attributes(LiveComponentClass::new(ClassInfo::new(
        "ComponentWithPaginationTrait",
    )))
}

/// `$component->getPagination()->getItems()`.
fn items(component: &mut TestComponent) -> Vec<Value> {
    component.get_pagination().unwrap().get_items().unwrap()
}

#[rstest]
fn testDefaultState() {
    assert_eq!(1, create_component(list(&[1, 2, 3])).state.page);
}

/// `[$a, $b, ...]`.
fn list(values: &[i64]) -> Value {
    Value::Array(PhpArray::list(ints(values)))
}

#[rstest]
fn testPageIsWritableAndSynchronizedWithTheUrl() {
    let class = trait_class();
    let attributes: Vec<&LiveProp> = class
        .live_props
        .iter()
        .filter(|(property, _)| property == "page")
        .map(|(_, attribute)| attribute)
        .collect();

    assert_eq!(1, attributes.len());

    let live_prop = attributes[0];

    assert!(live_prop.is_identity_writable());
    assert!(live_prop.url().is_some());
}

#[rstest]
#[case::go_to_page("goToPage")]
#[case::next_page("nextPage")]
#[case::previous_page("previousPage")]
fn testNavigationMethodsAreLiveActions(#[case] method: &str) {
    let attributes = trait_class()
        .method_attributes
        .into_iter()
        .filter(|(name, attribute)| name == method && *attribute == MethodAttribute::LiveAction)
        .count();

    assert_eq!(1, attributes);
}

#[rstest]
fn testBuilderOwnsTheSourceAndPageSize() {
    let mut component = create_component(range(1, 50));
    component.state.page = 2;

    let pagination = component.get_pagination().unwrap();

    assert_eq!(
        ints(&(11..=20).collect::<Vec<_>>()),
        pagination.get_items().unwrap()
    );
    assert_eq!(2, pagination.get_current_page());
    assert_eq!(10, pagination.get_items_per_page());
}

#[rstest]
fn testGetPaginationCachesResultForTheCurrentPage() {
    let mut component = create_component(range(1, 50));

    let first = component.get_pagination().unwrap();
    let second = component.get_pagination().unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(1, component.create_call_count);
}

#[rstest]
fn testChangingThePublicPageInvalidatesTheCachedResult() {
    let mut component = create_component(range(1, 100));

    component.get_pagination().unwrap();
    component.state.page = 2;
    component.get_pagination().unwrap();

    assert_eq!(2, component.create_call_count);
}

#[rstest]
fn testGoToPageChangesStateAndClearsCache() {
    let mut component = create_component(range(1, 100));
    component.get_pagination().unwrap();

    component.go_to_page(3).unwrap();

    assert_eq!(3, component.state.page);
    assert_eq!(Value::Int(21), items(&mut component)[0]);
    assert_eq!(2, component.create_call_count);
}

#[rstest]
fn testGoToPageRejectsInvalidState() {
    assert_error(
        create_component(range(1, 100)).go_to_page(0),
        INVALID_ARGUMENT_EXCEPTION,
        "Page must be greater than or equal to 1.",
    );
}

#[rstest]
fn testNextAndPreviousPageRespectAvailableNavigation() {
    let mut component = create_component(range(1, 25));

    component.next_page().unwrap();
    assert_eq!(2, component.state.page);

    component.previous_page().unwrap();
    assert_eq!(1, component.state.page);

    component.previous_page().unwrap();
    assert_eq!(1, component.state.page);

    component.state.page = 3;
    component.next_page().unwrap();
    assert_eq!(3, component.state.page);
}

#[rstest]
fn testResetPageIsAvailableForFilterChanges() {
    let mut component = create_component(range(1, 100));
    component.state.page = 4;

    component.reset_page();

    assert_eq!(1, component.state.page);
}

#[rstest]
fn testPaginationLinkAttributesBridgeLinksToTheLiveAction() {
    let mut link = PhpArray::new();
    link.insert(Key::from("relation"), Value::from("page"));
    link.insert(Key::from("url"), Value::from("/products/3"));
    link.insert(Key::from("page"), Value::Int(3));
    link.insert(Key::from("cursor"), Value::Null);

    let attributes = create_component(range(1, 50)).get_pagination_link_attributes()(&link);

    let mut expected = PhpArray::new();
    expected.insert(Key::from("data-action"), Value::from("live#action:prevent"));
    expected.insert(Key::from("data-live-action-param"), Value::from("goToPage"));
    expected.insert(Key::from("data-live-page-param"), Value::Int(3));
    assert_same(&expected, &attributes);
}

#[rstest]
fn testPagePropUrlParameterFollowsTheConfiguredPageParameter() {
    let mut component = TestComponent {
        state: PaginationState::default(),
        source: range(1, 10),
        paginator: Paginator::new(PaginatorArgs::new(adapters())),
        configure: |builder| builder.page_parameter("p"),
        create_call_count: 0,
    };

    let live_prop = LiveProp::new(LivePropArgs {
        writable: Writable::Bool(true),
        url: Some(UrlMapping::default()),
        modifier: Some("modifyPageProp".to_owned()),
        ..LivePropArgs::default()
    })
    .unwrap();
    let modified = component.modify_page_prop(&live_prop).unwrap();
    let url = modified.url().expect("a UrlMapping");

    assert_eq!(Some("p"), url.as_.as_deref());
    assert!(!url.map_path);
}

#[rstest]
fn testCapturesThePageRouteAndKeepsItDuringLiveRequests() {
    let url_generator = url_generator("demo_page", "/demo");

    let stack = RequestStack::default();
    let page_request = with_route(create("/demo"), "demo_page", PhpArray::new());
    stack.push(Handle::new(page_request));

    let mut component = create_routed_component(&stack, url_generator);
    component.set_pagination_request_stack(stack.clone());
    component.capture_pagination_route();

    assert_eq!(
        Some("demo_page"),
        component.state.pagination_route.as_deref()
    );

    // Live re-render: the current request now targets the internal component route
    stack.pop();
    let mut live_request = create("/_components/foo");
    live_request
        .attributes_mut()
        .set("_route", Value::from("ux_live_component"));
    stack.push(Handle::new(live_request));

    component.go_to_page(2).unwrap();

    assert_eq!(
        Some("/demo?page=3".to_owned()),
        component.get_pagination().unwrap().get_next_url().unwrap()
    );
}

#[rstest]
fn testAnAlreadyCapturedRouteIsNeverOverwritten() {
    let stack = RequestStack::default();
    let mut other_page_request = create("/other");
    other_page_request
        .attributes_mut()
        .set("_route", Value::from("other_page"));
    stack.push(Handle::new(other_page_request));

    let mut component = create_routed_component(&stack, empty_url_generator());
    component.set_pagination_request_stack(stack);
    component.state.pagination_route = Some("captured_page".to_owned());

    component.capture_pagination_route();

    assert_eq!(
        Some("captured_page"),
        component.state.pagination_route.as_deref()
    );
}

#[rstest]
fn testNeverCapturesTheInternalLiveComponentRoute() {
    let stack = RequestStack::default();
    let mut live_request = create("/_components/foo");
    live_request
        .attributes_mut()
        .set("_route", Value::from("ux_live_component"));
    stack.push(Handle::new(live_request));

    let mut component = create_routed_component(&stack, empty_url_generator());
    component.set_pagination_request_stack(stack);
    component.capture_pagination_route();

    assert!(component.state.pagination_route.is_none());
}

#[rstest]
fn testGoToPageArgumentIsExplicitlyMapped() {
    let attributes: Vec<_> = trait_class()
        .live_args
        .into_iter()
        .filter(|(method, parameter, _)| method == "goToPage" && parameter == "page")
        .collect();

    assert_eq!(1, attributes.len());
    assert_eq!(Some("page"), attributes[0].2.name.as_deref());
}
