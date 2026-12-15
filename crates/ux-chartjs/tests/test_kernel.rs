//! tests/Kernel/TwigAppKernel.php: `FrameworkBundle`, `TwigBundle`,
//! `StimulusBundle` and `ChartjsBundle`, on the classes PHP declared when
//! `data/kernel.json` was recorded (`scripts/record.sh chartjs-kernel`),
//! with the Rust constructors of the classes the kernel's services use.
//!
//! Upstream: symfony/ux-chartjs tests/Kernel/TwigAppKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use std::{env, fs, process};

use php_value::php_array;
use serde_json::Value as Json;
use symfony_cache::dependency_injection::register_classes as cache_classes;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_console_dependency_injection::register_classes as console_classes;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    BundleClasses, BundleInterface, SERVICES_BUNDLE, ServicesBundle, file_locator,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::{
    env_var_classes, logger_object, recorded_classes, service_locator, services_resetter,
};
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::{
    FrameworkBundle, cache_warmer as framework_cache_warmer, command, http_services, routing,
    secrets, test,
};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_stimulus_bundle::dependency_injection::service_objects::register_classes as stimulus_classes;
use symfony_stimulus_bundle::stimulus_bundle::StimulusBundle;
use symfony_twig_bundle::{TwigBundle, register_classes as twig_bundle_classes};
use symfony_ux_chartjs::chartjs_bundle::ChartjsBundle;
use symfony_ux_chartjs::register_classes as chartjs_classes;

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-chartjs-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's
/// checkout, the directory of its `composer.json`), which the recording
/// writes as `ROOT/project`. The kernel here has the same one: the cache
/// pools' namespaces hash it (`cache.prefix.seed`).
pub const PHP_PROJECT_DIR: &str = "/work/upstream/symfony/ux-chartjs";

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes and of the bundles' services; for [`Use::Boot`], also those of
/// the classes the kernel's boot creates.
pub fn classes(r#use: Use) -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    // For `Use::Compile`, the constructors of the classes PHP declared
    // only: some of these functions also declare classes PHP's install
    // lacks (`Redis` for symfony-cache's `redis` feature, console's
    // `SuggestMissingPackageSubscriber`), which change what the extensions
    // register. The booted kernel needs the classes PHP declared after the
    // recording; it takes only the constructors of the cache's and the
    // console's classes.
    let mut implementations = ClassRegistry::new();
    cache_classes(&mut implementations);
    console_classes(&mut implementations);
    let target = if r#use == Use::Compile {
        &mut implementations
    } else {
        &mut registry
    };
    env_var_classes::register_classes(target);
    service_locator::register_classes(target);
    event_dispatcher_classes(target);
    http_client_classes(target);
    twig_bundle_classes(target);
    stimulus_classes(target);
    chartjs_classes(target);
    registry.adopt_implementations(&implementations);
    if r#use == Use::Compile {
        return registry;
    }
    // The classes the kernel's boot creates (PHP declared them after the
    // recording).
    kernel_cache_warmer::register_classes(&mut registry);
    cache_clearer::register_classes(&mut registry);
    debug_handlers_listener::register_classes(&mut registry);
    log::register_classes(&mut registry);
    framework_cache_warmer::register_classes(&mut registry);
    test::register_classes(&mut registry);
    secrets::register_classes(&mut registry);
    logger_object::register_classes(&mut registry);
    services_resetter::register_classes(&mut registry);
    // The services of the `twig` service.
    routing::register_classes(&mut registry);
    http_services::register_classes(&mut registry);
    command::register_classes(&mut registry);
    file_locator::register_classes(&mut registry);
    config_run_time::register_classes(&mut registry);
    container_bag_object::register_classes(&mut registry);
    registry
}

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, and the packages only the root's require-dev reaches.
pub fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
}

/// `TwigAppKernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\Chartjs\\Tests\\Kernel\\TwigAppKernel";

/// What the kernel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// To boot, as upstream's tests do: `createTmpDir()` gives a new
    /// directory per call
    /// (`sys_get_temp_dir().'/chartjs_bundle/'.uniqid($type.'_', true)`).
    Boot,
    /// To compare its compiled container with PHP's: on the recorded
    /// classes only, in `ROOT/cache` and `ROOT/logs`.
    Compile,
}

/// `class TwigAppKernel extends Kernel`.
pub struct TwigAppKernel {
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    r#use: Use,
}

impl TwigAppKernel {
    /// The kernel's subclass, on [`classes()`].
    pub fn new(r#use: Use) -> Self {
        Self {
            classes: Arc::new(classes(r#use)),
            bundle_classes: BundleClasses::new()
                .with(SERVICES_BUNDLE, Vec::new(), || {
                    Arc::new(ServicesBundle::bundle())
                })
                .with(
                    FrameworkBundle::CLASS,
                    FrameworkBundle::required_bundles(),
                    || Arc::new(FrameworkBundle::new(Platform::default())),
                ),
            r#use,
        }
    }

    /// `createTmpDir($type)`.
    fn create_tmp_dir(&self, r#type: &str) -> String {
        static UNIQUE: AtomicUsize = AtomicUsize::new(0);
        let dir = match self.r#use {
            Use::Compile => format!("{}/{type}", *ROOT),
            Use::Boot => format!(
                "{}/chartjs_bundle/{type}_{}",
                *ROOT,
                UNIQUE.fetch_add(1, Ordering::SeqCst)
            ),
        };
        fs::create_dir_all(&dir).expect("tmp dir");
        dir
    }
}

impl KernelSubclass for TwigAppKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(Platform::default())),
            Arc::new(TwigBundle::new()),
            Arc::new(StimulusBundle::new()),
            // The root package of upstream's install.
            Arc::new(ChartjsBundle::at(PHP_PROJECT_DIR)),
        ])
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(PHP_PROJECT_DIR.to_owned())
    }

    fn get_cache_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(self.create_tmp_dir("cache"))
    }

    fn get_log_dir(&self, _kernel: &AppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(self.create_tmp_dir("logs")))
    }

    /// `$loader->load(static function (ContainerBuilder $container) {
    /// ... })`: the closure, run on the container.
    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        let mut container = container.lock().expect("the container is not poisoned");
        configure(&mut container)
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// The closure of `registerContainerConfiguration()`.
fn configure(container: &mut ContainerBuilder) -> Result<()> {
    container.load_from_extension(
        "framework",
        Some(php_array![
            "secret" => "$ecret",
            "test" => true,
            "http_method_override" => false,
            "php_errors" => php_array!["log" => true],
            // self::VERSION_ID >= 60200
            "handle_all_throwables" => true,
        ]),
    )?;
    container.load_from_extension(
        "twig",
        Some(php_array![
            "default_path" => format!("{PHP_PROJECT_DIR}/tests/Kernel/templates"),
            "strict_variables" => true,
        ]),
    )?;

    container
        .set_alias("test.chartjs.builder", "chartjs.builder")?
        .set_public(true);
    container
        .set_alias("test.chartjs.twig_extension", "chartjs.twig_extension")?
        .set_public(true);
    Ok(())
}

/// `new TwigAppKernel('test', true)`, after [`install()`].
pub fn kernel(r#use: Use) -> Arc<AppKernel<TwigAppKernel>> {
    install();
    Kernel::create("test", true, TwigAppKernel::new(r#use)).unwrap()
}
