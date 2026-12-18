//! Port of tests/Integration/InspectorTest.php.
//!
//! `testDoesNotRegisterAnAssetMapperPath` creates `test.asset_mapper`
//! with the constructors of `asset_mapper_services` (symfony-rs has none
//! for the `asset_mapper` services yet).
//!
//! `setUp()`'s directory is a new one under the system's temporary one
//! per test; `tearDown()` shuts the kernel down and removes it.
//!
//! Upstream: symfony/ux-inspector tests/Integration/InspectorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares the kernel (Arc), as PHP shares objects"
)]

use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::{Handle, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_asset_mapper::AssetMapperInterface as _;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::kernel::MicroAppKernel;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_routing::route_collection::RouteCollectionObject;
use symfony_ux_inspector::controller::inspector_controller::{
    CLASS as INSPECTOR_CONTROLLER, INSPECTOR_JS,
};

use crate::asset_mapper_services::asset_mapper;
use crate::inspector_kernel::{InspectorKernel, Options, ROOT, Use, kernel};

/// One kernel at a time: each thread has its own http-kernel program,
/// but PHPUnit runs one test at a time.
#[expect(
    clippy::disallowed_methods,
    reason = "a test that failed holding the lock leaves nothing to undo"
)]
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `InspectorTest`: the kernel and its directory.
struct Test {
    kernel: Option<Arc<MicroAppKernel<InspectorKernel>>>,
    directory: String,
}

impl Test {
    /// `setUp()`.
    fn set_up() -> Self {
        static UNIQUE: AtomicUsize = AtomicUsize::new(0);
        let directory = format!(
            "{}/ux-inspector-{}",
            *ROOT,
            UNIQUE.fetch_add(1, Ordering::SeqCst)
        );
        Self {
            kernel: None,
            directory,
        }
    }

    /// `$this->kernel = new InspectorKernel($environment, $debug, $this->directory, ...)`.
    fn kernel(
        &mut self,
        environment: &str,
        debug: bool,
        options: Options,
    ) -> Arc<MicroAppKernel<InspectorKernel>> {
        let kernel = kernel(Use::Boot, environment, debug, &self.directory, options).unwrap();
        self.kernel = Some(Arc::clone(&kernel));
        kernel
    }
}

impl Drop for Test {
    /// `tearDown()`.
    fn drop(&mut self) {
        if let Some(kernel) = self.kernel.take() {
            let _ = kernel.shutdown();
        }
        let _ = fs::remove_dir_all(&self.directory);
    }
}

/// `$kernel->handle(Request::create($uri, $method, server: $server))`.
fn handle(
    kernel: &MicroAppKernel<InspectorKernel>,
    uri: &str,
    method: &str,
    server: PhpArray,
) -> Handle<Response> {
    let request = Request::create_with(
        uri,
        Create {
            method: Some(method.into()),
            server,
            ..Create::default()
        },
    )
    .unwrap();
    let request: RequestHandle = Handle::new(request);
    kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
        .unwrap()
}

/// `$kernel->handle(Request::create($uri))`.
fn get(kernel: &MicroAppKernel<InspectorKernel>, uri: &str) -> Handle<Response> {
    handle(kernel, uri, "GET", PhpArray::new())
}

/// `$response->getStatusCode()`.
fn status(response: &Handle<Response>) -> i64 {
    response.with(Response::get_status_code)
}

/// `$response->getContent()`.
fn content(response: &Handle<Response>) -> String {
    response.with(|r| {
        r.get_content()
            .map_or_else(String::new, |c| c.to_string_lossy().into_owned())
    })
}

/// The script tag the listener injects.
const SCRIPT: &str = "<script type=\"module\" src=\"/_ux/inspector.js\"></script>";

#[test]
fn testServesStandaloneModuleAndInjectsItsUrl() {
    let _one = one_at_a_time();
    let mut test = Test::set_up();
    let kernel = test.kernel("dev", true, Options::default());
    let page = get(&kernel, "/");
    assert_eq!(200, status(&page));
    let html = content(&page);
    assert!(html.contains(SCRIPT), "{html}");
    assert!(html.find("<script").unwrap() < html.find("</head>").unwrap());
    assert_eq!(1, html.matches("<ux-inspector").count());
    assert!(html.contains("&quot;pull_tab&quot;:true"), "{html}");
    assert!(!html.contains("importmap"));

    let response = get(&kernel, "/_ux/inspector.js");
    assert!(response.with(|r| r.binary_file().is_some()));
    assert_eq!(200, status(&response));
    assert_eq!(
        Some("text/javascript; charset=UTF-8".to_owned()),
        response.with(|r| r
            .headers()
            .get("Content-Type", None)
            .map(|v| v.to_string_lossy().into_owned()))
    );
    assert!(response.with(|r| r.headers().has_cache_control_directive("private")));
    assert!(response.with(|r| r.headers().has_cache_control_directive("no-cache")));
    let expected = realpath(INSPECTOR_JS.as_bytes()).unwrap();
    assert_eq!(
        Some(expected),
        response.with(|r| r.binary_file().and_then(|f| f.get_file().get_real_path()))
    );
    let etag = response.with(Response::get_etag).unwrap();
    let cached = handle(
        &kernel,
        "/_ux/inspector.js",
        "GET",
        php_array!["HTTP_IF_NONE_MATCH" => Value::String(etag)],
    );
    assert_eq!(304, status(&cached));

    let head = handle(&kernel, "/_ux/inspector.js", "HEAD", PhpArray::new());
    assert_eq!(200, status(&head));
    let post = handle(&kernel, "/_ux/inspector.js", "POST", PhpArray::new());
    assert_eq!(405, status(&post));
    let unknown = get(&kernel, "/_ux/composer.json");
    assert_eq!(404, status(&unknown));
}

#[test]
fn testHiddenPullTabIsPassedToTheInjectedElement() {
    let _one = one_at_a_time();
    let mut test = Test::set_up();
    let kernel = test.kernel(
        "dev",
        true,
        Options {
            pull_tab: false,
            ..Options::default()
        },
    );
    let response = get(&kernel, "/");

    assert_eq!(200, status(&response));
    let html = content(&response);
    assert!(html.contains("<ux-inspector"));
    assert!(html.contains("&quot;pull_tab&quot;:false"), "{html}");
    assert!(html.contains(SCRIPT));
}

#[test]
fn testHonorsRoutePrefix() {
    let _one = one_at_a_time();
    let mut test = Test::set_up();
    let kernel = test.kernel(
        "dev",
        true,
        Options {
            route_prefix: "/tools".to_owned(),
            ..Options::default()
        },
    );
    let page = get(&kernel, "/");

    assert!(content(&page).contains("src=\"/tools/_ux/inspector.js\""));
    assert_eq!(200, status(&get(&kernel, "/tools/_ux/inspector.js")));
    assert_eq!(404, status(&get(&kernel, "/_ux/inspector.js")));
}

#[test]
fn testDoesNotRegisterAnAssetMapperPath() {
    // The module is served by a route. Registering an AssetMapper path as
    // well would put the Inspector in the importmap and load it twice.
    let _one = one_at_a_time();
    let mut test = Test::set_up();
    let kernel = test.kernel(
        "dev",
        true,
        Options {
            asset_mapper: true,
            ..Options::default()
        },
    );
    kernel.boot().unwrap();

    let mapper = kernel
        .get_container()
        .unwrap()
        .get("test.asset_mapper", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    assert!(
        asset_mapper(&mapper)
            .get_asset(b"@symfony/ux-inspector/inspector.js")
            .unwrap()
            .is_none()
    );
}

#[rstest]
#[case::debug_disabled("dev", false, true, true)]
#[case::configuration_disabled("dev", true, true, false)]
#[case::production_without_the_bundle("prod", false, false, true)]
// The fixture imports the routes unconditionally: an application that
// forgets when@dev must still expose nothing outside debug.
#[case::production_with_the_bundle_accidentally_enabled("prod", false, true, true)]
fn testDisabledInspectorHasNoRouteOrInjection(
    #[case] environment: &str,
    #[case] debug: bool,
    #[case] inspector: bool,
    #[case] enabled: bool,
) {
    let _one = one_at_a_time();
    let mut test = Test::set_up();
    let kernel = test.kernel(
        environment,
        debug,
        Options {
            inspector,
            enabled,
            ..Options::default()
        },
    );
    let page = get(&kernel, "/");
    assert_eq!(200, status(&page));
    let html = content(&page);
    assert!(!html.contains("<ux-inspector"));
    assert!(!html.contains("/_ux/inspector.js"));
    let container = kernel.get_container().unwrap();
    let router = container
        .get("router", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let collection = router
        .as_object()
        .unwrap()
        .call_method("getRouteCollection", &[])
        .unwrap()
        .unwrap();
    let collection = RouteCollectionObject::of(&collection).unwrap();
    assert!(
        collection
            .lock()
            .get(b"_ux_inspector_script")
            .unwrap()
            .is_none()
    );
    assert!(!container.has(INSPECTOR_CONTROLLER));
    assert_eq!(404, status(&get(&kernel, "/_ux/inspector.js")));
}
