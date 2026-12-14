//! Port of tests/EventListener/RefreshRoutesListenerTest.php. Upstream's
//! stub router gives the test's current routes; the event is the
//! request type it gives (`isMainRequest()`).
//!
//! Upstream: symfony/ux-router tests/EventListener/RefreshRoutesListenerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the listener shares its router, dumper and cache factory (Arc), as PHP shares objects"
)]

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use rstest::{fixture, rstest};
use symfony_config::ConfigCacheFactory;
use symfony_config::resource::file_resource::FileResource;
use symfony_filesystem::Filesystem;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;
use symfony_ux_router::cache_warmer::routes_cache_warmer::{DumpOptions, RouteCollectionSource};
use symfony_ux_router::error::Error;
use symfony_ux_router::event_listener::refresh_routes_listener::RefreshRoutesListener;
use symfony_ux_router::routes_dumper::RoutesDumper;

use crate::test_kernel::ROOT;

/// `HttpKernelInterface::MAIN_REQUEST`.
const MAIN_REQUEST: bool = true;
/// `HttpKernelInterface::SUB_REQUEST`.
const SUB_REQUEST: bool = false;

/// The test's state: `$dir`, `$resource` and `$routes`.
struct Test {
    dir: String,
    resource: String,
    routes: Arc<Mutex<RouteCollection>>,
}

/// The stub router: `getRouteCollection()` gives the test's routes.
struct StubRouter(Arc<Mutex<RouteCollection>>);

impl RouteCollectionSource for StubRouter {
    fn route_collection(&self) -> Result<RouteCollection, Error> {
        Ok(self.0.lock().unwrap().clone())
    }
}

impl Drop for Test {
    /// `tearDown()`.
    fn drop(&mut self) {
        let _ = Filesystem::new().remove(&[self.dir.as_bytes()]);
    }
}

/// `setUp()`.
#[fixture]
fn test() -> Test {
    static UNIQUE: AtomicUsize = AtomicUsize::new(0);
    let dir = format!(
        "{}/ux_router_refresh_{:08x}",
        *ROOT,
        UNIQUE.fetch_add(1, Ordering::SeqCst)
    );
    let resource = format!("{dir}/routes.php");
    Filesystem::new()
        .dump_file(resource.as_bytes(), b"<?php")
        .unwrap();
    let routes = Arc::new(Mutex::new(create_routes(&resource, &["app_home"])));
    Test {
        dir,
        resource,
        routes,
    }
}

impl Test {
    /// `createListener($patterns, $defaultLocale)`.
    fn create_listener(&self, patterns: &[&str], default_locale: &str) -> RefreshRoutesListener {
        RefreshRoutesListener::new(
            Arc::new(StubRouter(Arc::clone(&self.routes))),
            Arc::new(RoutesDumper::default()),
            Arc::new(ConfigCacheFactory::new(true)),
            &format!("{}/cache", self.dir),
            DumpOptions {
                dump_dir: format!("{}/routes", self.dir),
                dump_type_script: true,
                routes_patterns: patterns.iter().map(|p| (*p).to_owned()).collect(),
                default_locale: default_locale.to_owned(),
            },
        )
    }

    /// `$this->routes = $this->createRoutes($names)`.
    fn set_routes(&self, names: &[&str]) {
        *self.routes.lock().unwrap() = create_routes(&self.resource, names);
    }

    /// `file_get_contents($this->dir.'/routes/index.js')`.
    fn index_js(&self) -> String {
        fs::read_to_string(format!("{}/routes/index.js", self.dir)).unwrap()
    }
}

/// `createRoutes($names)`.
fn create_routes(resource: &str, names: &[&str]) -> RouteCollection {
    let mut routes = RouteCollection::new();
    for name in names {
        routes.add(*name, Route::new(format!("/{name}")).unwrap(), 0);
    }
    routes.add_resource(Arc::new(FileResource::new(resource.as_bytes()).unwrap()));
    routes
}

#[rstest]
fn testDumpsOnFirstRequest(test: Test) {
    test.create_listener(&["app_*"], "en")
        .invoke(MAIN_REQUEST)
        .unwrap();

    assert_eq!(
        (true, true, false),
        (
            test.index_js().contains("\"app_home\""),
            Path::new(&format!("{}/routes/index.d.ts", test.dir)).exists(),
            Path::new(&format!("{}/routes/ux_router", test.dir)).is_dir(),
        )
    );
}

#[rstest]
fn testDoesNotDumpAgainWhileRoutesAreFresh(test: Test) {
    let listener = test.create_listener(&["app_*"], "en");
    listener.invoke(MAIN_REQUEST).unwrap();

    test.set_routes(&["app_home", "app_new"]);
    listener.invoke(MAIN_REQUEST).unwrap();

    assert!(!test.index_js().contains("\"app_new\""));
}

#[rstest]
fn testDumpsAgainWhenARouteResourceChanges(test: Test) {
    let listener = test.create_listener(&["app_*"], "en");
    listener.invoke(MAIN_REQUEST).unwrap();

    test.set_routes(&["app_home", "app_new"]);
    // touch($this->resource, time() + 10)
    fs::File::options()
        .write(true)
        .open(&test.resource)
        .unwrap()
        .set_modified(SystemTime::now() + Duration::from_secs(10))
        .unwrap();
    listener.invoke(MAIN_REQUEST).unwrap();

    assert!(test.index_js().contains("\"app_new\""));
}

#[rstest]
fn testDumpsAgainWhenTheDumpedFileWasRemoved(test: Test) {
    let listener = test.create_listener(&["app_*"], "en");
    listener.invoke(MAIN_REQUEST).unwrap();

    fs::remove_file(format!("{}/routes/index.js", test.dir)).unwrap();
    listener.invoke(MAIN_REQUEST).unwrap();

    assert!(Path::new(&format!("{}/routes/index.js", test.dir)).exists());
}

#[rstest]
fn testDumpsAgainWhenTheConfigurationChanges(test: Test) {
    test.create_listener(&["app_*"], "en")
        .invoke(MAIN_REQUEST)
        .unwrap();
    test.create_listener(&["!app_*"], "en")
        .invoke(MAIN_REQUEST)
        .unwrap();

    assert!(!test.index_js().contains("\"app_home\""));
}

#[rstest]
fn testDumpsAgainWhenSwitchingBackToAPreviousConfiguration(test: Test) {
    test.create_listener(&["app_*"], "en")
        .invoke(MAIN_REQUEST)
        .unwrap();
    test.create_listener(&["!app_*"], "en")
        .invoke(MAIN_REQUEST)
        .unwrap();
    test.create_listener(&["app_*"], "en")
        .invoke(MAIN_REQUEST)
        .unwrap();

    assert!(test.index_js().contains("\"app_home\""));
}

#[rstest]
fn testDumpsAgainWhenTheDefaultLocaleChanges(test: Test) {
    test.create_listener(&["app_*"], "en")
        .invoke(MAIN_REQUEST)
        .unwrap();
    test.create_listener(&["app_*"], "fr")
        .invoke(MAIN_REQUEST)
        .unwrap();

    assert!(
        test.index_js()
            .contains("export const defaultLocale = \"fr\";")
    );
}

#[rstest]
fn testDumpsAgainWhenTheDumpedFileWasModified(test: Test) {
    let listener = test.create_listener(&["app_*"], "en");
    listener.invoke(MAIN_REQUEST).unwrap();

    fs::write(
        format!("{}/routes/index.js", test.dir),
        "export const routes = {};",
    )
    .unwrap();
    listener.invoke(MAIN_REQUEST).unwrap();

    assert!(test.index_js().contains("\"app_home\""));
}

#[rstest]
fn testIgnoresSubRequests(test: Test) {
    test.create_listener(&["app_*"], "en")
        .invoke(SUB_REQUEST)
        .unwrap();

    assert!(!Path::new(&format!("{}/routes/index.js", test.dir)).exists());
}
