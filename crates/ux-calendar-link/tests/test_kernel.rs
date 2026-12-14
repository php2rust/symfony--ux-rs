//! tests/Fixtures/TestKernel.php: `FrameworkBundle`, `TwigBundle` and
//! `UXCalendarLinkBundle` with `MicroKernelTrait`, on the classes PHP
//! declared when `data/kernel.json` was recorded (`scripts/record.sh
//! calendar-link-kernel`), with the Rust constructors of the classes the
//! kernel's services use. [`kernel_test_case()`] is a `KernelTestCase`
//! (`KERNEL_CLASS` is upstream's `TestKernel`).
//!
//! The cache and log directories are `ROOT/cache` and `ROOT/log`
//! (upstream: `sys_get_temp_dir().'/ux-calendar-link/'.spl_object_hash($this)`),
//! and one kernel runs at a time ([`one_at_a_time()`]).
//!
//! Upstream: symfony/ux-calendar-link tests/Fixtures/TestKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Once};
use std::{env, fs, process};

use php_value::php_array;
use serde_json::Value as Json;
use symfony_cache::dependency_injection::register_classes as cache_classes;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{AbstractKernel, BundleInterface, file_locator};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::{
    env_var_classes, logger_object, recorded_classes, service_locator, services_resetter,
};
use symfony_dotenv::Globals;
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_framework_bundle::test::{
    KernelTestCase, KernelTestCaseHooks, TestKernel as BootedKernel,
};
use symfony_framework_bundle::{
    FrameworkBundle, cache_warmer as framework_cache_warmer, clock_services, command,
    http_services, request_services, routing, secrets, test,
};
use symfony_http_kernel::kernel::Kernel;
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_twig_bridge::service::register_templates;
use symfony_twig_bundle::{TwigBundle, register_classes as twig_bundle_classes};
use symfony_ux_calendar_link::register_classes as calendar_link_classes;
use symfony_ux_calendar_link::ux_calendar_link_bundle::UxCalendarLinkBundle;

use crate::generated::fixtures;

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-calendar-link-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's
/// checkout, the directory of its `composer.json`), which the recording
/// writes as `ROOT/project`. The kernel here has the same one: the
/// cache pools' namespaces hash it (`cache.prefix.seed`), and the
/// kernel writes nothing there.
pub const PHP_PROJECT_DIR: &str = "/work/upstream/symfony/ux-calendar-link";

/// What the kernel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// To boot, as upstream's `KernelTestCase` does.
    Boot,
    /// To compare its compiled container with PHP's: on the recorded
    /// classes only.
    Compile,
}

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes and of the bundles' services; for [`Use::Boot`], also those of
/// the classes the kernel's boot creates.
pub fn classes(r#use: Use) -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    env_var_classes::register_classes(&mut registry);
    service_locator::register_classes(&mut registry);
    event_dispatcher_classes(&mut registry);
    cache_classes(&mut registry);
    twig_bundle_classes(&mut registry);
    calendar_link_classes(&mut registry);
    if r#use == Use::Compile {
        return registry;
    }
    // The classes the kernel's boot creates (PHP declared them after the
    // recording).
    kernel_cache_warmer::register_classes(&mut registry);
    cache_clearer::register_classes(&mut registry);
    debug_handlers_listener::register_classes(&mut registry);
    log::register_classes(&mut registry);
    logger_object::register_classes(&mut registry);
    services_resetter::register_classes(&mut registry);
    framework_cache_warmer::register_classes(&mut registry);
    test::register_classes(&mut registry);
    secrets::register_classes(&mut registry);
    routing::register_classes(&mut registry);
    http_services::register_classes(&mut registry);
    request_services::register_classes(&mut registry);
    command::register_classes(&mut registry);
    clock_services::register_classes(&mut registry);
    file_locator::register_classes(&mut registry);
    config_run_time::register_classes(&mut registry);
    container_bag_object::register_classes(&mut registry);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    registry
}

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, and the packages only the root's require-dev reaches.
pub fn install() {
    static TEMPLATES: Once = Once::new();
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
    TEMPLATES.call_once(|| {
        register_templates("ux-calendar-link kernel", || fixtures::TEMPLATES);
    });
}

/// `final class TestKernel extends Kernel { use MicroKernelTrait; }`.
pub struct TestKernel {
    pub classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for TestKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(PHP_PROJECT_DIR.to_owned())
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/cache", *ROOT))
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/log", *ROOT)))
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(self.platform())),
            Arc::new(TwigBundle::new()),
            Arc::new(UxCalendarLinkBundle::bundle()),
        ])
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        container.extension(
            "framework",
            php_array![
                "test" => true,
                "secret" => "test",
                "http_method_override" => false,
                "handle_all_throwables" => true,
                "php_errors" => php_array!["log" => true],
                "router" => php_array!["utf8" => true],
            ],
            false,
        )?;

        container.extension(
            "twig",
            php_array!["default_path" => format!("{PHP_PROJECT_DIR}/tests/Fixtures/templates")],
            false,
        )?;
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `new TestKernel($environment, $debug)`, after [`install()`].
pub fn kernel(r#use: Use, environment: &str, debug: bool) -> Result<BootedKernel> {
    let kernel: BootedKernel = test_kernel(r#use, environment, debug)?;
    Ok(kernel)
}

/// [`kernel()`], with its own type (for the parent methods).
pub fn test_kernel(
    r#use: Use,
    environment: &str,
    debug: bool,
) -> Result<Arc<MicroAppKernel<TestKernel>>> {
    install();
    AbstractKernel::with_globals(
        environment,
        debug,
        Kernel::wrap(MicroKernel::new(TestKernel {
            classes: Arc::new(classes(r#use)),
        })),
        Arc::new(Mutex::new(Globals::new())),
    )
}

/// A test class that extends `KernelTestCase`, with `KERNEL_CLASS` set
/// to `TestKernel` (upstream's phpunit.xml.dist).
pub struct Hooks(pub &'static str);

impl KernelTestCaseHooks for Hooks {
    fn class(&self) -> &str {
        self.0
    }

    fn get_kernel_class(&self, _test: &KernelTestCase<Self>) -> Result<String> {
        Ok(KERNEL_CLASS.to_owned())
    }

    fn new_kernel(
        &self,
        class: &str,
        environment: &str,
        debug: bool,
    ) -> Option<Result<BootedKernel>> {
        (class == KERNEL_CLASS).then(|| kernel(Use::Boot, environment, debug))
    }
}

/// `TestKernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\CalendarLink\\Tests\\Fixtures\\TestKernel";

/// A `KernelTestCase` of this kernel.
pub type TestCase = KernelTestCase<Hooks>;

/// The `KernelTestCase` of the test class `class`.
pub fn kernel_test_case(class: &'static str) -> KernelTestCase<Hooks> {
    KernelTestCase::with_globals(Hooks(class), Arc::new(Mutex::new(Globals::new())))
}

/// One kernel at a time: the kernels share `ROOT/cache`, as PHPUnit
/// runs one test at a time.
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    // a test that failed holding the lock leaves nothing to undo
    LOCK.clear_poison();
    LOCK.lock().expect("one kernel at a time")
}
