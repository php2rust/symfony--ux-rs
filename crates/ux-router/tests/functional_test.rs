//! Port of tests/Functional: `WarmupTest` (on what tests/bootstrap.php's
//! cache warm-up dumps), `DumpOnContainerBuildTest`,
//! `CacheWarmupCommandTest` and `WarmCacheCommandTest`, on the booted test
//! kernels.
//!
//! Upstream: symfony/ux-router tests/Functional/WarmupTest.php

use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::PhpArray;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_framework_bundle::console::Application;

use crate::route_loaders::Routes;
use crate::test_kernel::{
    ROOT, Use, Which, dump_dir, kernel, project_dir, stable_cache_dir_kernel,
};

/// `sys_get_temp_dir().'/router_bundle/'.uniqid($prefix, true)`.
fn tmp_dir(prefix: &str) -> String {
    static UNIQUE: AtomicUsize = AtomicUsize::new(0);
    format!(
        "{}/router_bundle/{prefix}{}",
        *ROOT,
        UNIQUE.fetch_add(1, Ordering::SeqCst)
    )
}

/// `new Filesystem()->remove($dir)` of `tearDown()`.
struct TearDown(String);

impl Drop for TearDown {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// tests/bootstrap.php: `cache:clear -vv` on a new `FrameworkAppKernel`
/// (which triggers the Symfony Router and UX Router cache warmers), run
/// once; gives `__DIR__.'/../../var/routes'`. symfony-rs has no
/// `cache:clear` yet, so this runs `cache:warmup`, which runs the same
/// cache warmers.
fn bootstrap() -> &'static str {
    static DUMP_DIR: OnceLock<String> = OnceLock::new();
    DUMP_DIR.get_or_init(|| {
        let var = format!("{}/var", project_dir());
        let _ = fs::remove_dir_all(&var);
        let mut application = Application::new(kernel(Which::Framework, Use::Boot)).unwrap();
        let mut tester = CommandTester::new(application.find("cache:warmup").unwrap());
        tester
            .execute(PhpArray::new(), ExecuteOptions::default())
            .unwrap();
        assert_eq!(0, tester.get_status_code().unwrap());
        format!("{var}/routes")
    })
}

/// `ParsesDumpedRoutesTrait::parseDumpedRoutes($file)`: the JSON object
/// between the first `{` and the last `}`.
fn parse_dumped_routes(file: &str) -> serde_json::Map<String, serde_json::Value> {
    let content = fs::read_to_string(file).unwrap();
    let start = content.find('{').unwrap();
    let end = content.rfind('}').unwrap();
    serde_json::from_str(&content[start..=end]).unwrap()
}

#[test]
fn testCacheClearDumpsExposedRoutes() {
    let dump_dir = bootstrap();

    assert!(Path::new(&format!("{dump_dir}/index.d.ts")).exists());
    let routes = parse_dumped_routes(&format!("{dump_dir}/index.js"));

    assert_eq!(
        (true, true, false, false, false),
        (
            routes.contains_key("app_home"),
            routes.contains_key("legacy_search"),
            routes.contains_key("app_admin_dashboard"),
            routes.contains_key("app_private"),
            routes.contains_key("internal_hidden"),
        )
    );
}

#[test]
fn testCacheClearDumpsTheDefaultLocale() {
    let dump_dir = bootstrap();

    assert!(
        fs::read_to_string(format!("{dump_dir}/index.js"))
            .unwrap()
            .ends_with("export const defaultLocale = \"fr\";\n")
    );
}

/// `DumpOnContainerBuildTest::setUp()`: a new directory and a new
/// environment (`'test'.bin2hex(random_bytes(4))`) per test.
fn container_build() -> (TearDown, String) {
    static UNIQUE: AtomicUsize = AtomicUsize::new(0);
    let environment = format!("test{:08x}", UNIQUE.fetch_add(1, Ordering::SeqCst));
    (TearDown(tmp_dir("container_build_")), environment)
}

#[test]
fn testCreatesTheDumpDirectoryWithoutDumpingTheRoutes() {
    let (tmp, environment) = container_build();
    let kernel = stable_cache_dir_kernel(&tmp.0, &environment, Routes::File);

    kernel.boot().unwrap();

    assert!(Path::new(&dump_dir(&tmp.0)).is_dir());
    assert!(!Path::new(&format!("{}/index.js", dump_dir(&tmp.0))).exists());
}

#[test]
fn testCreatesTheDumpDirectoryWhenTheRoutesCannotBeLoaded() {
    let (tmp, environment) = container_build();
    let kernel = stable_cache_dir_kernel(&tmp.0, &environment, Routes::Database);

    kernel.boot().unwrap();

    assert!(Path::new(&dump_dir(&tmp.0)).is_dir());
}

/// Runs the console command `name` of the kernel for `routes`.
fn run(tmp: &TearDown, routes: Routes, name: &str) -> Result<i64, String> {
    let kernel = stable_cache_dir_kernel(&tmp.0, "test", routes);
    let mut application = Application::new(kernel).unwrap();
    let mut tester = CommandTester::new(application.find(name).unwrap());
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .map_err(|e| e.to_string())
}

/// `CacheWarmupCommandTest`.
#[test]
fn testRunsTheCacheWarmersInPriorityOrderWithoutADumpDirectory() {
    let tmp = TearDown(tmp_dir("cache_warmup_"));

    assert_eq!(Ok(0), run(&tmp, Routes::Entity, "cache:warmup"));

    assert!(Path::new(&format!("{}/index.js", dump_dir(&tmp.0))).exists());
}

/// `WarmCacheCommandTest` (functional).
#[test]
fn testFailsWhenTheRoutesCannotBeLoaded() {
    let tmp = TearDown(tmp_dir("warm_cache_"));

    let error = run(&tmp, Routes::Database, "ux:router:warm-cache").unwrap_err();

    assert!(error.contains("The database is not reachable."), "{error}");
}
