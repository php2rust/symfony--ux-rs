//! tests/Kernel: `EmptyAppKernel` (`UXRouterBundle`),
//! `FrameworkAppKernel` (and `FrameworkBundle`) and
//! `StableCacheDirAppKernel`, with `AppKernelTrait`'s cache and log
//! directories, on the classes PHP declared when `data/kernel.json` was
//! recorded (`scripts/record.sh router-kernel`), with the Rust
//! constructors of the classes the kernels' services use.
//!
//! The router's `routes.php` resource is the port in
//! [`crate::fixture_routes`], registered on the `PhpFileLoader` the
//! router's loader makes.
//!
//! Upstream: symfony/ux-router tests/Kernel/FrameworkAppKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Once};
use std::{env, fs, process};

use php_value::php_array;
use serde_json::Value as Json;
use symfony_cache::dependency_injection::register_classes as cache_classes;
use symfony_config::composer;
use symfony_config::file_locator_object::FileLocatorObject;
use symfony_config::loader::LoaderInterface;
use symfony_config::loader::loader_object::LoaderObject;
use symfony_console_dependency_injection::register_classes as console_classes;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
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
    FrameworkBundle, command, http_services, request_services, secrets, test,
};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_routing::loader::php_file_loader::PhpFileLoader;
use symfony_ux_router::dependency_injection::service_objects::register_classes as router_classes;
use symfony_ux_router::ux_router_bundle::UxRouterBundle;

use crate::fixture_routes::routes_php;
use crate::route_loaders::{self, Routes};

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-router-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's
/// checkout, the directory of its `composer.json`), which the recording
/// writes as `ROOT/project`. The kernel compiled for [`Use::Compile`]
/// has the same one: the cache pools' namespaces hash it
/// (`cache.prefix.seed`).
pub const PHP_PROJECT_DIR: &str = "/work/upstream/symfony/ux-router";

/// The project directory of a booted kernel: `ROOT/project`, where the
/// kernel can write (`var/routes`).
pub fn project_dir() -> String {
    static ONCE: Once = Once::new();
    let dir = format!("{}/project", *ROOT);
    ONCE.call_once(|| {
        fs::create_dir_all(format!("{dir}/tests/Fixtures")).expect("fixtures");
        fs::write(
            format!("{dir}/tests/Fixtures/routes.php"),
            include_bytes!("Fixtures/routes.php"),
        )
        .expect("routes.php");
    });
    dir
}

/// `PhpFileLoader::class`.
const PHP_FILE_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\PhpFileLoader";

/// `new PhpFileLoader($locator, $env)` of the router's loader, which
/// knows the port of the project's `tests/Fixtures/routes.php`.
fn register_php_file_loader(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(PHP_FILE_LOADER)
        .map_or_else(|| ClassMetadata::class(PHP_FILE_LOADER), |c| (*c).clone())
        .with_constructor(|arguments| {
            let locator = arguments
                .values()
                .next()
                .and_then(FileLocatorObject::of)
                .expect("the loader's locator");
            let env = arguments
                .values()
                .nth(1)
                .and_then(php_value::Value::to_php_string)
                .map(|env| env.to_string_lossy().into_owned());
            let loader = PhpFileLoader::new(locator, env.as_deref());
            loader.register(
                &format!("{}/tests/Fixtures/routes.php", project_dir()),
                routes_php(),
            );
            Ok(LoaderObject::value(loader))
        });
    registry.add_class(metadata);
}

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes and of the bundles' services; for [`Use::Boot`], also those of
/// the classes the kernel's boot creates.
pub fn classes(r#use: Use) -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    env_var_classes::register_classes(&mut registry);
    service_locator::register_classes(&mut registry);
    event_dispatcher_classes(&mut registry);
    console_classes(&mut registry);
    http_client_classes(&mut registry);
    cache_classes(&mut registry);
    router_classes(&mut registry);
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
    test::register_classes(&mut registry);
    secrets::register_classes(&mut registry);
    http_services::register_classes(&mut registry);
    request_services::register_classes(&mut registry);
    command::register_classes(&mut registry);
    file_locator::register_classes(&mut registry);
    config_run_time::register_classes(&mut registry);
    container_bag_object::register_classes(&mut registry);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    register_php_file_loader(&mut registry);
    route_loaders::register_classes(&mut registry);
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

/// One of the test kernels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// `EmptyAppKernel`.
    Empty,
    /// `FrameworkAppKernel`.
    Framework,
}

impl Which {
    /// The kernel's short class name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "EmptyAppKernel",
            Self::Framework => "FrameworkAppKernel",
        }
    }

    /// The kernel's class.
    const fn class(self) -> &'static str {
        match self {
            Self::Empty => "Symfony\\UX\\Router\\Tests\\Kernel\\EmptyAppKernel",
            Self::Framework => "Symfony\\UX\\Router\\Tests\\Kernel\\FrameworkAppKernel",
        }
    }
}

/// What the kernel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// To boot, as upstream's tests do: `createTmpDir()` gives a new
    /// directory per call
    /// (`sys_get_temp_dir().'/router_bundle/'.uniqid($type.'_', true)`).
    Boot,
    /// To compare its compiled container with PHP's: on the recorded
    /// classes only, in `ROOT/cache` and `ROOT/logs`.
    Compile,
}

/// `class FrameworkAppKernel extends Kernel` and the other test kernels.
pub struct AppKernelSubclass {
    which: Which,
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    r#use: Use,
    /// `StableCacheDirAppKernel`'s `$tmpDir`.
    tmp_dir: Option<String>,
    routes: Routes,
}

impl AppKernelSubclass {
    /// The kernel's subclass, on [`classes()`].
    pub fn new(which: Which, r#use: Use) -> Self {
        let classes = Arc::new(classes(r#use));
        let bundle_classes = FrameworkBundle::installed_component_bundles(
            BundleClasses::new()
                .with(SERVICES_BUNDLE, Vec::new(), || {
                    Arc::new(ServicesBundle::bundle())
                })
                .with(
                    FrameworkBundle::CLASS,
                    FrameworkBundle::required_bundles(),
                    || Arc::new(FrameworkBundle::new(Platform::default())),
                ),
            &classes,
        );
        Self {
            which,
            classes,
            bundle_classes,
            r#use,
            tmp_dir: None,
            routes: Routes::File,
        }
    }

    /// `new StableCacheDirAppKernel($tmpDir)`'s subclass, or that of the
    /// kernel that extends it for `routes`.
    pub fn stable_cache_dir(tmp_dir: &str, routes: Routes) -> Self {
        Self {
            routes,
            tmp_dir: Some(tmp_dir.to_owned()),
            ..Self::new(Which::Framework, Use::Boot)
        }
    }

    /// `createTmpDir($type)`, or `StableCacheDirAppKernel`'s
    /// `$this->tmpDir.'/'.$type`.
    fn create_tmp_dir(&self, r#type: &str) -> String {
        static UNIQUE: AtomicUsize = AtomicUsize::new(0);
        if let Some(tmp_dir) = &self.tmp_dir {
            return format!("{tmp_dir}/{type}");
        }
        let dir = match self.r#use {
            Use::Compile => format!("{}/{type}", *ROOT),
            Use::Boot => format!(
                "{}/router_bundle/{type}_{}",
                *ROOT,
                UNIQUE.fetch_add(1, Ordering::SeqCst)
            ),
        };
        fs::create_dir_all(&dir).expect("tmp dir");
        dir
    }
}

impl KernelSubclass for AppKernelSubclass {
    fn class(&self) -> &'static str {
        match (self.routes, &self.tmp_dir) {
            (Routes::Entity, _) => "Symfony\\UX\\Router\\Tests\\Kernel\\EntityRoutesAppKernel",
            (Routes::Database, _) => {
                "Symfony\\UX\\Router\\Tests\\Kernel\\UnreachableDatabaseAppKernel"
            }
            (Routes::File, Some(_)) => {
                "Symfony\\UX\\Router\\Tests\\Kernel\\StableCacheDirAppKernel"
            }
            (Routes::File, None) => self.which.class(),
        }
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(match self.which {
            Which::Empty => vec![Arc::new(UxRouterBundle::bundle())],
            Which::Framework => vec![
                Arc::new(FrameworkBundle::new(Platform::default())),
                Arc::new(UxRouterBundle::bundle()),
            ],
        })
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(match self.r#use {
            Use::Compile => PHP_PROJECT_DIR.to_owned(),
            Use::Boot => project_dir(),
        })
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
        match self.which {
            // registerContainerConfiguration() does nothing.
            Which::Empty => Ok(()),
            Which::Framework => {
                configure_framework(&mut container, self.r#use)?;
                self.tmp_dir.as_ref().map_or(Ok(()), |tmp_dir| {
                    configure_dump_directory(&mut container, tmp_dir)
                })?;
                route_loaders::configure(&mut container, self.routes)
            }
        }
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// The closure of `FrameworkAppKernel::registerContainerConfiguration()`.
fn configure_framework(container: &mut ContainerBuilder, _use: Use) -> Result<()> {
    container.load_from_extension(
        "framework",
        Some(php_array![
            "secret" => "$ecret",
            "test" => true,
            "http_method_override" => false,
            "default_locale" => "fr",
            "router" => php_array![
                "resource" => "%kernel.project_dir%/tests/Fixtures/routes.php",
                "utf8" => true,
            ],
        ]),
    )?;
    container.load_from_extension(
        "ux_router",
        Some(php_array!["routes" => php_array!["app_*", "!app_admin_*"]]),
    )?;
    Ok(())
}

/// The closure `StableCacheDirAppKernel::registerContainerConfiguration()`
/// adds.
fn configure_dump_directory(container: &mut ContainerBuilder, tmp_dir: &str) -> Result<()> {
    container.load_from_extension(
        "ux_router",
        Some(php_array!["dump_directory" => dump_dir(tmp_dir)]),
    )?;
    Ok(())
}

/// `StableCacheDirAppKernel::getDumpDir()`.
pub fn dump_dir(tmp_dir: &str) -> String {
    format!("{tmp_dir}/routes")
}

/// `new <Which>AppKernel('test', true)`, after [`install()`].
pub fn kernel(which: Which, r#use: Use) -> Arc<AppKernel<AppKernelSubclass>> {
    install();
    Kernel::create("test", true, AppKernelSubclass::new(which, r#use)).unwrap()
}

/// `new StableCacheDirAppKernel($tmpDir, $environment)`, or the kernel that
/// extends it for `routes`, after [`install()`].
pub fn stable_cache_dir_kernel(
    tmp_dir: &str,
    environment: &str,
    routes: Routes,
) -> Arc<AppKernel<AppKernelSubclass>> {
    install();
    Kernel::create(
        environment,
        true,
        AppKernelSubclass::stable_cache_dir(tmp_dir, routes),
    )
    .unwrap()
}
