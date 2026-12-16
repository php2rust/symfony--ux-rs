//! tests/AppKernel.php: `FrameworkBundle` and `UXNativeBundle`, with
//! `tests/config.php` (ported in [`config_php()`]) and an empty
//! `tests/routes.php`, on the classes PHP declared when
//! `data/kernel.json` was recorded (`scripts/record.sh native-kernel`),
//! with the Rust constructors of the classes the kernel's services use.
//! [`kernel_test_case()`] is a `KernelTestCase` (`KERNEL_CLASS` is
//! upstream's `AppKernel`, phpunit.xml.dist).
//!
//! The package's files the kernel loads (`tests/config.php`,
//! `tests/routes.php`, `config/services.php`, `config/debug.php`) are
//! placeholders under `ROOT/project`, for the loaders to locate; the
//! loaders run their Rust ports. One kernel runs at a time
//! ([`one_at_a_time()`]), as the kernels share `ROOT/project/var`.
//!
//! Upstream: symfony/ux-native tests/AppKernel.php tests/config.php tests/routes.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Once, PoisonError};
use std::{env, fs, process};

use php_value::{PhpArray, PhpObject, Thrown, Value, php_array};
use serde_json::Value as Json;
use symfony_cache::dependency_injection::register_classes as cache_classes;
use symfony_config::composer;
use symfony_config::file_locator_object::FileLocatorObject;
use symfony_config::loader::LoaderInterface;
use symfony_config::loader::loader_object::LoaderObject;
use symfony_console_dependency_injection::{
    CONSOLE_BUNDLE, ConsoleBundle, register_classes as console_classes,
};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, SERVICES_BUNDLE, ServicesBundle, file_locator,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{
    ConfigCallable, IgnoreErrors, PhpFile, PhpFileLoader, SharedContainer, from_config_error,
};
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::{
    env_var_classes, logger_object, recorded_classes, service_locator, services_resetter,
};
use symfony_dotenv::Globals;
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_filesystem::Filesystem;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::test::{KernelTestCase, KernelTestCaseHooks, TestKernel};
use symfony_framework_bundle::{
    FrameworkBundle, cache_warmer as framework_cache_warmer, command, http_services,
    request_services, routing, secrets, test,
};
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_routing::loader::php_file_loader::{
    PhpFile as RoutesFile, PhpFileLoader as RoutingPhpFileLoader,
};
use symfony_ux_native::config::php_files_in;
use symfony_ux_native::configuration::CONFIGURATION_CLASS;
use symfony_ux_native::register_classes as native_classes;
use symfony_ux_native::ux_native_bundle::UxNativeBundle;

use crate::fixtures::{
    ANDROID_CONFIGURATION_FACTORY, IOS_CONFIGURATION_FACTORY, register_classes as fixture_classes,
};

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-native-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package copied to
/// `/tmp/ux-native` by the recorder), which the recording writes as
/// `ROOT/project`. The kernel compiled for [`Use::Compile`] has the same
/// one: the cache pools' namespaces hash it (`cache.prefix.seed`).
pub const PHP_PROJECT_DIR: &str = "/tmp/ux-native";

/// `AppKernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\Native\\Tests\\AppKernel";

/// The package's files the kernel loads, by path from the package
/// directory: placeholders, which the loaders locate.
const PACKAGE_FILES: [&str; 5] = [
    "composer.json",
    "tests/config.php",
    "tests/routes.php",
    "config/services.php",
    "config/debug.php",
];

/// `ROOT/project`: the package directory, where the kernel's files are
/// (`__DIR__` of `AppKernel` is its `tests`) and, for [`Use::Boot`], the
/// project directory, where the kernel writes `var/`.
pub fn package_dir() -> String {
    static ONCE: Once = Once::new();
    let dir = format!("{}/project", *ROOT);
    ONCE.call_once(|| {
        for file in PACKAGE_FILES {
            let path = format!("{dir}/{file}");
            if let Some((parent, _)) = path.rsplit_once('/') {
                fs::create_dir_all(parent).expect("package directory");
            }
            fs::write(&path, "<?php // ported in crates/ux-native\n").expect("package file");
        }
    });
    dir
}

/// What the kernel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// To boot, as upstream's tests do.
    Boot,
    /// To compare its compiled container with PHP's: on the recorded
    /// classes only, in PHP's project directory.
    Compile,
}

/// `Symfony\Component\Routing\Loader\PhpFileLoader`.
const ROUTING_PHP_FILE_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\PhpFileLoader";

/// `tests/routes.php`: no route ("return 404 for any path not
/// intercepted by a higher-priority listener").
fn routes_php() -> RoutesFile {
    RoutesFile::callable(|_routes| Ok(()))
}

/// `new PhpFileLoader($locator, $env)` of the router's loader, which
/// knows the port of `tests/routes.php`.
fn routing_php_file_loader(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(ROUTING_PHP_FILE_LOADER)
        .map_or_else(
            || ClassMetadata::class(ROUTING_PHP_FILE_LOADER),
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let locator = arguments
                .values()
                .next()
                .and_then(FileLocatorObject::of)
                .expect("the loader's locator");
            let env = arguments
                .values()
                .nth(1)
                .and_then(Value::to_php_string)
                .map(|env| env.to_string_lossy().into_owned());
            let loader = RoutingPhpFileLoader::new(locator, env.as_deref());
            loader.register(&format!("{}/tests/routes.php", package_dir()), routes_php());
            Ok(LoaderObject::value(loader))
        });
    registry.add_class(metadata);
}

/// `Symfony\Component\Filesystem\Filesystem`.
const FILESYSTEM: &str = "Symfony\\Component\\Filesystem\\Filesystem";

/// The `filesystem` service: symfony-rs has the component but no
/// constructor for its service. The tests call its `remove()`.
#[derive(Debug)]
struct FilesystemObject;

impl PhpObject for FilesystemObject {
    fn class(&self) -> &str {
        FILESYSTEM
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["remove".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("remove") {
            return None;
        }
        let files: Vec<Vec<u8>> = match arguments.first() {
            Some(Value::Array(files)) => files
                .values()
                .filter_map(Value::to_php_string)
                .map(|f| f.as_bytes().to_vec())
                .collect(),
            Some(file) => file
                .to_php_string()
                .map_or_else(Vec::new, |f| vec![f.as_bytes().to_vec()]),
            None => Vec::new(),
        };
        let files: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();
        Some(
            Filesystem::new()
                .remove(&files)
                .map(|()| Value::Null)
                .map_err(|e| {
                    Thrown::new(
                        e.class().name(),
                        String::from_utf8_lossy(e.message()).into_owned(),
                        0,
                    )
                }),
        )
    }
}

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes and of the bundles' services; for [`Use::Boot`], also those of
/// the classes the kernel's boot creates, and the code of the test
/// configuration factories.
pub fn classes(r#use: Use) -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    env_var_classes::register_classes(&mut registry);
    service_locator::register_classes(&mut registry);
    event_dispatcher_classes(&mut registry);
    console_classes(&mut registry);
    cache_classes(&mut registry);
    native_classes(&mut registry);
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
    file_locator::register_classes(&mut registry);
    config_run_time::register_classes(&mut registry);
    container_bag_object::register_classes(&mut registry);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    routing_php_file_loader(&mut registry);
    let filesystem = registry
        .class(FILESYSTEM)
        .map_or_else(|| ClassMetadata::class(FILESYSTEM), |c| (*c).clone())
        .with_constructor(|_| Ok(Value::new_object(FilesystemObject)));
    registry.add_class(filesystem);
    // The code of the test configuration factories (their metadata is
    // PHP's).
    let mut fixtures = ClassRegistry::new();
    fixture_classes(&mut fixtures);
    registry.adopt_implementations(&fixtures);
    registry
}

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, the packages only the root's require-dev reaches, and the
/// root package (symfony/ux-native).
pub fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
    composer::set_root_package("symfony/ux-native");
}

/// `tests/config.php`.
fn config_php() -> PhpFile {
    PhpFile::callable(ConfigCallable::new(|arguments| {
        configure(&arguments.configurator)
    }))
}

/// The closure `tests/config.php` returns.
fn configure(container: &ContainerConfigurator) -> Result<()> {
    let dir = format!("{}/tests", package_dir());
    let services = container.services()?;
    let services_defaults = services.defaults().autowire(true)?.autoconfigure(true)?;
    drop(services_defaults);

    let _ = container.parameters().set("kernel.debug", true)?;

    container.import(
        &format!("{dir}/../config/services.php"),
        None,
        IgnoreErrors::Bool(false),
        &Value::Null,
    )?;
    container.import(
        &format!("{dir}/../config/debug.php"),
        None,
        IgnoreErrors::Bool(false),
        &Value::Null,
    )?;

    container.extension(
        "ux_native",
        php_array!["output_dir" => "%kernel.cache_dir%/output"],
        false,
    )?;
    container.extension(
        "framework",
        php_array![
            "test" => true,
            "secret" => "test",
            "http_method_override" => true,
            "handle_all_throwables" => true,
            "router" => php_array![
                "utf8" => true,
                "resource" => format!("{dir}/routes.php"),
                "type" => "php",
            ],
            "assets" => php_array!["enabled" => true],
            "default_locale" => "en",
            "php_errors" => php_array!["log" => true],
        ],
        false,
    )?;

    services.set(Some(IOS_CONFIGURATION_FACTORY), None)?;
    services
        .set(Some(".ux_native.config.ios_v1"), Some(CONFIGURATION_CLASS))?
        .factory(php_array![IOS_CONFIGURATION_FACTORY, "v1"])?
        .tag(
            "ux_native.configuration",
            php_array!["path" => "/config/ios_v1.json"],
        )?;

    // AndroidConfigurationFactory uses #[AsNativeConfiguration] attribute on methods
    services.set(Some(ANDROID_CONFIGURATION_FACTORY), None)?;
    Ok(())
}

/// `final class AppKernel extends Kernel`.
pub struct AppKernelSubclass {
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    r#use: Use,
}

impl AppKernelSubclass {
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
                )
                // `#[RequiredBundle(ConsoleBundle::class)]` of
                // `FrameworkBundle`: symfony/console is installed.
                .with(CONSOLE_BUNDLE, ConsoleBundle::required_bundles(), || {
                    Arc::new(ConsoleBundle::bundle())
                }),
            r#use,
        }
    }
}

impl KernelSubclass for AppKernelSubclass {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    /// `registerBundles()`.
    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(Platform::default())),
            // The package of upstream's install.
            Arc::new(UxNativeBundle::at(package_dir())),
        ])
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(match self.r#use {
            Use::Compile => PHP_PROJECT_DIR.to_owned(),
            Use::Boot => package_dir(),
        })
    }

    /// `$loader->load(__DIR__.'/config.php')`.
    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        _container: &SharedContainer,
        loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        loader
            .load(
                &Value::from(format!("{}/tests/config.php", package_dir())),
                None,
            )
            .map_err(|e| from_config_error(&e))?;
        Ok(())
    }

    fn register_php_files(&self, loader: &PhpFileLoader) {
        let dir = package_dir();
        loader.register(&format!("{dir}/tests/config.php"), config_php());
        for (path, file) in php_files_in(
            &format!("{dir}/config/services.php"),
            &format!("{dir}/config/debug.php"),
        ) {
            loader.register(&path, file);
        }
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `new AppKernel($environment)` (debug false), after [`install()`].
pub fn kernel(r#use: Use, environment: &str) -> Result<Arc<AppKernel<AppKernelSubclass>>> {
    install();
    AbstractKernel::with_globals(
        environment,
        false,
        Kernel::wrap(AppKernelSubclass::new(r#use)),
        Arc::new(Mutex::new(Globals::new())),
    )
}

/// A test class that extends `KernelTestCase` or `WebTestCase`, with
/// `KERNEL_CLASS` set to `AppKernel` (upstream's phpunit.xml.dist).
pub struct Hooks(pub &'static str);

impl KernelTestCaseHooks for Hooks {
    fn class(&self) -> &str {
        self.0
    }

    fn get_kernel_class(&self, _test: &KernelTestCase<Self>) -> Result<String> {
        Ok(KERNEL_CLASS.to_owned())
    }

    /// `new AppKernel($environment)`: the constructor takes no `$debug`.
    fn new_kernel(
        &self,
        class: &str,
        environment: &str,
        _debug: bool,
    ) -> Option<Result<TestKernel>> {
        (class == KERNEL_CLASS).then(|| {
            let kernel: TestKernel = kernel(Use::Boot, environment)?;
            Ok(kernel)
        })
    }
}

/// The `KernelTestCase` of the test class `class`.
pub fn kernel_test_case(class: &'static str) -> KernelTestCase<Hooks> {
    KernelTestCase::with_globals(Hooks(class), Arc::new(Mutex::new(Globals::new())))
}

/// One kernel at a time: the kernels share `ROOT/project/var`, as
/// PHPUnit runs one test at a time.
#[expect(
    clippy::disallowed_methods,
    reason = "a test that failed holding the lock leaves nothing to undo"
)]
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}
