//! Port of tests/Integration/UXPaginationIntegrationTest.php: boots a
//! real kernel with `FrameworkBundle` + `TwigBundle` + `UXPaginationBundle`
//! and exercises the whole chain: container wiring, adapter discovery,
//! Twig rendering with translations.
//!
//! Upstream: symfony/ux-pagination tests/Integration/UXPaginationIntegrationTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel test case is shared as Rc, as PHPUnit shares the test case; services are Arc"
)]
#![expect(
    clippy::significant_drop_tightening,
    reason = "a test case keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use std::rc::Rc;
use std::sync::{Arc, MutexGuard};

use php_value::{Handle, Key, PhpArray, Value, php_array};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_framework_bundle::test::{KernelTestCase, TestContainer};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_ux_live_component::test::interacts_with_live_components::InteractsWithLiveComponents as _;
use symfony_ux_live_component::test::test_live_component::TestLiveComponent;
use symfony_ux_pagination::dependency_injection::service_objects::PaginatorObject;
use symfony_ux_pagination::twig::{PaginationExtension, PaginationRenderer, RenderOptions};
use symfony_ux_pagination::{
    NumberedPaginationInterface as _, Pagination, PaginationInterface as _, Paginator,
};
use twig::Environment;

use crate::adapter::orm_support::{self, AUTHOR, author, id_of};
use crate::integration::kernel_fixtures;
use crate::test_kernel::{Hooks, NAMED_PAGINATOR_CONSUMER, kernel_test_case, one_at_a_time};

const CLASS: &str = "Symfony\\UX\\Pagination\\Tests\\Integration\\UXPaginationIntegrationTest";

/// `PaginatorInterface::class`.
const PAGINATOR_INTERFACE: &str = "Symfony\\UX\\Pagination\\PaginatorInterface";

/// The test case. Dropping it is the test's `tearDown()`.
struct Case {
    case: Rc<KernelTestCase<Hooks>>,
    _one: MutexGuard<'static, ()>,
}

impl Case {
    /// `self::bootKernel()`.
    fn boot() -> Self {
        Self::boot_in("test")
    }

    /// `self::bootKernel(['environment' => $environment])`.
    fn boot_in(environment: &str) -> Self {
        let one = one_at_a_time();
        kernel_fixtures::declare();
        let case = Rc::new(kernel_test_case(CLASS));
        let options = if environment == "test" {
            PhpArray::new()
        } else {
            php_array!["environment" => environment]
        };
        case.boot_kernel(&options).expect("bootKernel");
        Self { case, _one: one }
    }

    /// `self::getContainer()->get($id)`.
    fn get(&self, id: &str) -> Value {
        let container = self.case.get_container().expect("getContainer");
        TestContainer::from_value(&container)
            .expect("test container")
            .get(id, InvalidBehavior::Exception)
            .expect(id)
            .expect(id)
    }

    /// `self::getContainer()->has($id)`.
    fn has(&self, id: &str) -> bool {
        let container = self.case.get_container().expect("getContainer");
        TestContainer::from_value(&container)
            .expect("test container")
            .has(id)
            .expect(id)
    }

    /// `self::getContainer()->get(PaginatorInterface::class)`.
    fn paginator(&self) -> Arc<Paginator> {
        paginator_of(&self.get(PAGINATOR_INTERFACE))
    }

    /// `self::getContainer()->get(Environment::class)`.
    fn twig(&self) -> Rc<Environment> {
        EnvironmentObject::of(&self.get("Twig\\Environment"))
            .expect("Twig\\Environment")
            .environment()
            .expect("environment")
    }

    /// `$this->createLiveComponent($name, $data)`.
    fn create_live_component(&self, name: &str, data: PhpArray) -> TestLiveComponent {
        self.case
            .create_live_component(name, data, None)
            .unwrap_or_else(|e| panic!("createLiveComponent({name}): {e:?}"))
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = self.case.tear_down();
    }
}

/// The paginator of a `PaginatorInterface` service.
fn paginator_of(service: &Value) -> Arc<Paginator> {
    PaginatorObject::of(service)
        .expect("a PaginatorInterface")
        .expect("paginator")
}

/// `range($from, $to)`.
fn range(from: i64, to: i64) -> Value {
    Value::Array(PhpArray::list((from..=to).map(Value::Int)))
}

/// `$twig->getRuntime(PaginationExtension::class)->renderPagination($pagination,
/// theme: $theme)`.
fn render_pagination(twig: &Environment, pagination: &Value, theme: Option<&str>) -> String {
    let runtime = twig
        .runtime_of::<PaginationExtension>(PaginationExtension::CLASS)
        .expect("getRuntime");
    runtime
        .render_pagination(
            pagination,
            &RenderOptions {
                theme: theme.map(str::to_owned),
                ..RenderOptions::default()
            },
        )
        .expect("renderPagination")
}

/// `$twig->createTemplate($template)->render(['pagination' => $pagination])`.
fn render_template(twig: &Environment, template: &str, pagination: &Value) -> String {
    let wrapper = twig
        .create_template(template.as_bytes(), None)
        .expect("createTemplate");
    let html = wrapper
        .render(twig, php_array!["pagination" => pagination.clone()])
        .expect("render");
    String::from_utf8_lossy(&html).into_owned()
}

/// `$paginator->query(range(1, $count))->perPage(10)->path('/items')->paginate(page: $page)`.
fn items_page(paginator: &Paginator, count: i64, page: i64) -> Value {
    let pagination = paginator
        .query(range(1, count))
        .expect("query")
        .per_page(10)
        .expect("perPage")
        .path("/items")
        .paginate(Some(page))
        .expect("paginate");
    Value::Object(Arc::new(pagination))
}

/// `(string) $component->render()`.
fn render(component: &mut TestLiveComponent) -> String {
    component.render().expect("render").to_string()
}

/// `$component->call($action, $arguments)`.
fn call_action(component: &mut TestLiveComponent, action: &str, arguments: PhpArray) {
    component
        .call(action, arguments, PhpArray::new())
        .unwrap_or_else(|e| panic!("call({action}): {e:?}"));
}

/// `$component->response()->isSuccessful()`.
fn is_successful(component: &mut TestLiveComponent) -> bool {
    component
        .response()
        .expect("response")
        .with(Response::is_successful)
}

/// `assertMatchesRegularExpression('/<nav[^>]+class="ux-pagination/', $html)`.
fn nav_has_class(html: &str) -> bool {
    html.match_indices("<nav").any(|(at, _)| {
        let rest = &html[at + 4..];
        let tag = rest.split('>').next().unwrap_or_default();
        tag.find("class=\"ux-pagination")
            .is_some_and(|position| position > 0)
    })
}

#[test]
fn testPaginatorServiceIsAutowirable() {
    let test = Case::boot();

    let paginator = test.get(PAGINATOR_INTERFACE);

    assert!(
        paginator
            .as_object()
            .is_some_and(|p| p.instance_of(PAGINATOR_INTERFACE))
    );
}

#[test]
fn testNamedPaginatorSupportsSymfonyAutowiringConventions() {
    let test = Case::boot();

    let consumer = test.get(NAMED_PAGINATOR_CONSUMER);
    let properties = consumer.as_object().expect("consumer").properties();
    let property = |name: &str| {
        properties
            .get(&Key::from(name))
            .cloned()
            .unwrap_or_default()
    };

    assert!(property("blogPaginator").identical(&property("targetedPaginator")));
    assert!(property("blogPaginator").identical(&property("explicitPaginator")));

    let pagination = paginator_of(&property("blogPaginator"))
        .paginate(range(1, 120), Some(5), None)
        .expect("paginate");
    assert_eq!(12, pagination.get_items_per_page());
    assert_eq!("p", pagination.get_page_parameter_name());
    assert_eq!(8, pagination.get_pages().unwrap().count().unwrap());
}

#[test]
fn testPaginatorIsInjectedIntoAControllerAction() {
    let test = Case::boot_in("controller_injection");
    let kernel = test.case.kernel().expect("kernel");
    let request = Handle::new(Request::create("/_ux-pagination/controller").unwrap());
    let response = kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
        .expect("handle");

    assert_eq!(200, response.with(Response::get_status_code));
    assert_eq!(
        "Symfony\\UX\\Pagination\\Paginator",
        response.with(|r| r
            .get_content()
            .map_or_default(|c| c.to_string_lossy().into_owned()))
    );

    kernel
        .as_terminable()
        .expect("TerminableInterface")
        .terminate(&request, &response)
        .expect("terminate");
}

#[test]
fn testRendererServiceIsConfigured() {
    let test = Case::boot();

    assert!(
        test.get("ux_pagination.renderer")
            .as_object()
            .is_some_and(|renderer| renderer.instance_of(PaginationRenderer::CLASS))
    );
}

#[test]
fn testTwigRegistersThePaginationFunctions() {
    let test = Case::boot();

    let twig = test.twig();

    assert!(twig.function(b"ux_pagination").unwrap().is_some());
    assert!(twig.function(b"pagination_head").unwrap().is_none());
}

#[test]
fn testArrayAdapterIsWired() {
    let test = Case::boot();

    let paginator = test.paginator();

    let pagination: Pagination = paginator
        .paginate(range(1, 45), Some(2), Some(10))
        .expect("paginate");

    assert!(
        Value::Array(PhpArray::list(pagination.get_items().unwrap())).identical(&range(11, 20))
    );
    assert_eq!(Some(45), pagination.get_total_items().unwrap());
    assert_eq!(Some(5), pagination.get_total_pages().unwrap());
}

#[test]
fn testDoctrineOrmAdapterIsTagged() {
    let test = Case::boot();

    assert!(test.has("ux_pagination.adapter.doctrine_orm"));
}

#[test]
fn testDoctrineDbalAdapterIsTagged() {
    let test = Case::boot();

    assert!(test.has("ux_pagination.adapter.doctrine_dbal"));
}

#[test]
fn testTwigFunctionRendersNavigationWithTranslations() {
    let test = Case::boot();

    let paginator = test.paginator();
    let twig = test.twig();

    let pagination = items_page(&paginator, 100, 3);

    let html = render_pagination(&twig, &pagination, None);

    assert!(nav_has_class(&html), "{html}");
    assert!(!html.contains("data-controller="));
    assert!(html.contains("aria-current=\"page\""));
    assert!(html.contains("Previous"));
    assert!(html.contains("Next"));
    assert!(!html.contains("pagination.previous"));
    assert!(html.contains("21-30"));
    assert!(html.contains("100"));
}

#[test]
fn testBootstrapThemeRenders() {
    let test = Case::boot();

    let paginator = test.paginator();
    let twig = test.twig();

    let pagination = items_page(&paginator, 50, 1);

    let html = render_pagination(
        &twig,
        &pagination,
        Some("@UXPagination/theme/bootstrap.html.twig"),
    );

    assert!(html.contains("pagination"));
    assert!(html.contains("ux-pagination-bootstrap"));
}

#[test]
fn testConfiguredThemeIsUsedByDefault() {
    let test = Case::boot_in("bootstrap_theme");

    let paginator = test.paginator();
    let twig = test.twig();

    let pagination = items_page(&paginator, 50, 2);

    let html = render_pagination(&twig, &pagination, None);

    assert!(html.contains("ux-pagination-bootstrap"));
    assert!(!html.contains("ux-pagination-tailwind"));
}

#[test]
fn testExplicitThemeOverridesConfiguredTheme() {
    let test = Case::boot_in("bootstrap_theme");

    let paginator = test.paginator();
    let twig = test.twig();

    let pagination = items_page(&paginator, 50, 2);

    let html = render_pagination(
        &twig,
        &pagination,
        Some("@UXPagination/theme/tailwind.html.twig"),
    );

    assert!(html.contains("ux-pagination-tailwind"));
    assert!(!html.contains("ux-pagination-bootstrap"));
}

/// The template of `testDocumentedTwigComponentRenders()`.
const DOCUMENTED_COMPONENT: &str = "<twig:ux:pagination
    :pagination=\"pagination\"
    theme=\"@UXPagination/theme/tailwind.html.twig\"
    class=\"product-pages\"
    :navigationAttributes=\"{class: 'product-pages__controls'}\"
    :linkAttributes=\"{class: 'product-pages__link'}\"
/>";

#[test]
fn testDocumentedTwigComponentRenders() {
    let test = Case::boot();

    let paginator = test.paginator();
    let twig = test.twig();

    let pagination = items_page(&paginator, 50, 2);

    let html = render_template(&twig, DOCUMENTED_COMPONENT, &pagination);

    assert!(html.contains("<nav"));
    assert!(html.contains("ux-pagination-tailwind"));
    assert!(html.contains("product-pages"));
    assert!(html.contains("product-pages__controls"));
    assert!(html.contains("product-pages__link"));
    assert!(!html.contains("theme="));
}

#[test]
fn testTwigComponentUsesTheConfiguredTheme() {
    let test = Case::boot_in("bootstrap_theme");

    let paginator = test.paginator();
    let twig = test.twig();

    let pagination = items_page(&paginator, 50, 2);

    let html = render_template(
        &twig,
        "<twig:ux:pagination :pagination=\"pagination\" />",
        &pagination,
    );

    assert!(html.contains("ux-pagination-bootstrap"));
    assert!(!html.contains("ux-pagination-tailwind"));
}

/// The template of `testTwigComponentThemeOverridesTheConfiguredTheme()`.
const THEMED_COMPONENT: &str = "<twig:ux:pagination
    :pagination=\"pagination\"
    theme=\"@UXPagination/theme/tailwind.html.twig\"
/>";

#[test]
fn testTwigComponentThemeOverridesTheConfiguredTheme() {
    let test = Case::boot_in("bootstrap_theme");

    let paginator = test.paginator();
    let twig = test.twig();

    let pagination = items_page(&paginator, 50, 2);

    let html = render_template(&twig, THEMED_COMPONENT, &pagination);

    assert!(html.contains("ux-pagination-tailwind"));
    assert!(!html.contains("ux-pagination-bootstrap"));
}

#[test]
fn testInfoFallsBackToEnglishWithoutTranslator() {
    let test = Case::boot_in("no_translator");

    let paginator = test.paginator();

    let pagination = paginator
        .paginate(range(1, 100), Some(3), Some(10))
        .expect("paginate");

    assert_eq!("Showing 21-30 of 100", pagination.get_info().unwrap());
}

#[test]
fn testPaginatesRealQueryBuilderThroughContainerService() {
    let test = Case::boot();

    let entity_manager = orm_support::create(&[AUTHOR], None);
    for i in 1..=12 {
        orm_support::persist(&entity_manager, &author(&format!("Author {i}")));
    }
    orm_support::flush(&entity_manager);

    let query_builder = orm_support::source(&entity_manager, |query_builder| {
        query_builder
            .select(vec![Value::from("a")])?
            .from(AUTHOR, "a", None)?
            .order_by("a.id", Some("ASC".into()))
            .map(drop)
    });

    let paginator = test.paginator();

    let pagination = paginator
        .paginate(query_builder, Some(2), Some(5))
        .expect("paginate");

    assert_eq!(Some(12), pagination.get_total_items().unwrap());
    assert_eq!(Some(3), pagination.get_total_pages().unwrap());
    let ids: Vec<i64> = pagination.get_items().unwrap().iter().map(id_of).collect();
    assert_eq!(vec![6, 7, 8, 9, 10], ids);
}

#[test]
fn testDefaultTemplateRendersCursorPagination() {
    let test = Case::boot();

    let paginator = test.paginator();
    let twig = test.twig();

    let source = Value::Array(PhpArray::list(
        (1..=30).map(|i| Value::Array(php_array!["id" => i])),
    ));
    let pagination = paginator
        .cursor(source)
        .expect("cursor")
        .order_by(&["id"], "ASC")
        .expect("orderBy")
        .context("events")
        .expect("context")
        .per_page(10)
        .expect("perPage")
        .path("/items")
        .paginate()
        .expect("paginate");

    let html = render_pagination(&twig, &Value::Object(Arc::new(pagination)), None);

    assert!(html.contains("class=\"ux-pagination\""));
    assert!(html.contains("cursor="));
    assert!(html.contains("Next"));
}

#[test]
fn testComponentWithPaginationTraitHandlesARealLiveComponentAction() {
    let test = Case::boot();

    let mut component = test.create_live_component("live_pagination", PhpArray::new());
    let initial_html = render(&mut component);

    assert!(
        initial_html.contains("data-controller=\"live\""),
        "{initial_html}"
    );
    assert!(initial_html.contains("<p data-current-page>1</p>"));
    assert!(initial_html.contains("href=\"/products?page=2\""));
    assert!(initial_html.contains("data-live-page-param=\"2\""));

    call_action(&mut component, "goToPage", php_array!["page" => 2]);
    let updated_html = render(&mut component);

    assert!(is_successful(&mut component));
    assert!(
        updated_html.contains("<p data-current-page>2</p>"),
        "{updated_html}"
    );
    assert!(updated_html.contains("href=\"/products\""));
    assert!(updated_html.contains("aria-current=\"page\">"));
    let page = component
        .component()
        .expect("component")
        .properties()
        .get(&Key::from("page"))
        .cloned();
    assert!(Value::Int(2).identical(&page.unwrap_or_default()));
}

#[test]
fn testBundleTemplateOverrideAppliesToTheDefaultTheme() {
    let test = Case::boot();

    let paginator = test.paginator();
    let twig = test.twig();

    let pagination = items_page(&paginator, 100, 3);

    let html = render_pagination(&twig, &pagination, None);

    assert!(html.contains("<!--app-label-override-->"), "{html}");
    assert!(html.contains("Previous"));
}

#[test]
fn testCapturedRouteKeepsLinkUrlsStableAcrossLiveRerenders() {
    let test = Case::boot();

    let mut component = test.create_live_component(
        "live_pagination_auto",
        php_array!["paginationRoute" => "ux_pagination_test_products"],
    );

    let initial_html = render(&mut component);
    assert!(
        initial_html.contains("href=\"/products?page=2\""),
        "{initial_html}"
    );

    call_action(&mut component, "goToPage", php_array!["page" => 2]);
    let updated_html = render(&mut component);

    assert!(is_successful(&mut component));
    assert!(
        updated_html.contains("href=\"/products?page=3\""),
        "{updated_html}"
    );
    assert!(updated_html.contains("href=\"/products\""));
    assert!(!updated_html.contains("href=\"/_components"));
}
