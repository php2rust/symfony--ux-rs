//! tests/Fixtures/InspectorKernel.php: `FrameworkBundle` and, unless
//! `$inspector` is false, `UXInspectorBundle`, with `MicroKernelTrait`,
//! on the classes PHP declared when `data/kernel.json` was recorded
//! (`scripts/record.sh inspector-kernel`), with the Rust constructors of
//! the classes the kernel's services use.
//!
//! The kernel's controllers (its own `page()` and the bundle's
//! `InspectorController`) are the http-kernel program of the thread
//! ([`declare_program()`]). The route import of `config/routes.php` is
//! the port in [`symfony_ux_inspector::config`], registered on the
//! `PhpFileLoader` the router's loader makes.
//!
//! The kernel runs in web mode: see [`globals()`].
//!
//! Upstream: symfony/ux-inspector tests/Fixtures/InspectorKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::result::Result as StdResult;
use std::sync::{Arc, LazyLock, Mutex};
use std::{env, fs, process};

use php_value::constants::Registry;
use php_value::{Handle, PhpArray, PhpString, Value, php_array};
use serde_json::Value as Json;
use symfony_cache::dependency_injection::register_classes as cache_classes;
use symfony_config::file_locator_object::FileLocatorObject;
use symfony_config::loader::LoaderInterface;
use symfony_config::loader::loader_object::LoaderObject;
use symfony_config::{Error as ConfigError, composer};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{AbstractKernel, BundleInterface, file_locator};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::logger_object::NULL_LOGGER;
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::{
    env_var_classes, logger_object, recorded_classes, service_locator, services_resetter,
};
use symfony_dotenv::Globals;
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_framework_bundle::{
    FrameworkBundle, cache_warmer as framework_cache_warmer, clock_services, command,
    http_services, request_services, routing, secrets, test,
};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry as HttpClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::kernel::Kernel;
use symfony_http_kernel::program::{self, Program};
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_routing::loader::configurator::RoutingConfigurator;
use symfony_routing::loader::configurator::traits::{AddTrait as _, RouteTrait as _};
use symfony_routing::loader::php_file_loader::PhpFileLoader;
use symfony_ux_inspector::config::{ROUTES_PHP, routes_php};
use symfony_ux_inspector::dependency_injection::service_objects::declare_controller_class;
use symfony_ux_inspector::register_classes as inspector_classes;
use symfony_ux_inspector::ux_inspector_bundle::UxInspectorBundle;

use crate::asset_mapper_services;

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-inspector-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// `InspectorKernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\Inspector\\Tests\\Fixtures\\InspectorKernel";

/// `PhpFileLoader::class` of symfony/routing.
const PHP_FILE_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\PhpFileLoader";

/// `__DIR__.'/../../config/routes.php'`: the package's file in the
/// embedded vendor directory.
pub fn routes_php_path() -> String {
    format!("vendor://{ROUTES_PHP}")
}

/// `new PhpFileLoader($locator, $env)` of the router's loader, which
/// knows the port of the package's `config/routes.php`.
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
                .and_then(Value::to_php_string)
                .map(|env| env.to_string_lossy().into_owned());
            let loader = PhpFileLoader::new(locator, env.as_deref());
            loader.register(&routes_php_path(), routes_php());
            Ok(LoaderObject::value(loader))
        });
    registry.add_class(metadata);
}

/// What the kernel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// To boot, as upstream's tests do.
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
    http_client_classes(&mut registry);
    cache_classes(&mut registry);
    inspector_classes(&mut registry);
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
    register_php_file_loader(&mut registry);
    asset_mapper_services::register_classes(&mut registry);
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

/// The page `page()` returns.
pub const PAGE: &str = "<!DOCTYPE html><html><head><title>Inspector</title></head><body><main data-controller=\"hello\">Hello</main></body></html>";

/// `InspectorKernel::page()`: `new Response(PAGE, headers: ['Content-Type' => 'text/html'])`.
fn page() -> StdResult<ControllerResult, Throwable> {
    let headers = ResponseHeaderBag::new([("Content-Type", "text/html")])
        .map_err(|e| Arc::new(e) as Throwable)?;
    let response = Response::new(Some(PhpString::from(PAGE)), 200, headers)
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// Declares the program of this thread: the kernel's `page()` and the
/// bundle's controller.
pub fn declare_program() {
    let unbound = Controller::new(|_| {
        Err(PhpException::new(
            PhpClass::Error,
            format!("Non-static method {KERNEL_CLASS}::page() cannot be called statically"),
        )
        .throwable())
    })
    .with_name(format!("{KERNEL_CLASS}::page"));
    let mut classes = HttpClassRegistry::new();
    classes
        .declare_class(
            Class::new(KERNEL_CLASS)
                .with_method(Method::new("page", unbound).with_this(|_, _| page())),
        )
        .expect("kernel class");
    classes
        .declare_class(declare_controller_class())
        .expect("controller class");
    program::declare(Program::new(classes, Registry::default()));
}

/// `InspectorKernel`'s constructor arguments after `$environment`,
/// `$debug` and `$directory`.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's constructor arguments"
)]
pub struct Options {
    pub inspector: bool,
    pub enabled: bool,
    pub asset_mapper: bool,
    pub route_prefix: String,
    pub pull_tab: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            inspector: true,
            enabled: true,
            asset_mapper: false,
            route_prefix: String::new(),
            pull_tab: true,
        }
    }
}

/// `final class InspectorKernel extends Kernel { use MicroKernelTrait; }`.
pub struct InspectorKernel {
    classes: Arc<ClassRegistry>,
    directory: String,
    /// The project directory, when it is not `directory`: PHP's for
    /// [`Use::Compile`].
    project_dir: Option<String>,
    options: Options,
}

/// The project directory PHP's kernel had when it was recorded (a new
/// one under `sys_get_temp_dir()`, kept as it is in the recording): the
/// kernel compiled for [`Use::Compile`] has the same one, as the cache
/// pools' namespaces hash it (`cache.prefix.seed`).
pub fn php_project_dir() -> String {
    let xml = DATA["containers"]["InspectorKernel"]
        .as_str()
        .expect("container");
    let start = "<parameter key=\"kernel.project_dir\">";
    let from = xml.find(start).expect("kernel.project_dir") + start.len();
    let to = from + xml[from..].find('<').expect("end of kernel.project_dir");
    xml[from..to].to_owned()
}

impl MicroKernelSubclass for InspectorKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    fn methods(&self) -> Vec<String> {
        vec!["page".to_owned()]
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self
            .project_dir
            .clone()
            .unwrap_or_else(|| self.directory.clone()))
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/cache", self.directory))
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/log", self.directory)))
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        let mut bundles: Vec<Arc<dyn BundleInterface>> =
            vec![Arc::new(FrameworkBundle::new(self.platform()))];
        if self.options.inspector {
            bundles.push(Arc::new(UxInspectorBundle::bundle()));
        }
        Ok(bundles)
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        container
            .services()?
            .set(Some("logger"), Some(NULL_LOGGER))?;
        // Only testDoesNotRegisterAnAssetMapperPath() needs AssetMapper: the
        // Inspector is served by a route and never touches the importmap.
        if self.options.asset_mapper {
            let _alias = container
                .services()?
                .alias("test.asset_mapper", "asset_mapper")?
                .public();
        }
        container.extension(
            "framework",
            php_array![
                "secret" => "inspector-test",
                "http_method_override" => false,
                "router" => php_array!["utf8" => true],
                "asset_mapper" => php_array![
                    "enabled" => self.options.asset_mapper,
                    "paths" => PhpArray::new(),
                ],
            ],
            false,
        )?;
        if self.options.inspector {
            container.extension(
                "ux_inspector",
                php_array![
                    "enabled" => self.options.enabled,
                    "pull_tab" => self.options.pull_tab,
                ],
                false,
            )?;
        }
        Ok(())
    }

    fn configure_routes(
        &self,
        _kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> StdResult<(), ConfigError> {
        if self.options.inspector {
            routes
                .import(routes_php_path(), None, false, &Value::Null)?
                .prefix(self.options.route_prefix.as_str(), true)?;
        }
        routes
            .add("page", "/")?
            .controller(php_array![KERNEL_CLASS, "page"])?;
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `new InspectorKernel($environment, $debug, $directory, ...$options)`,
/// after [`install()`] and [`declare_program()`].
pub fn kernel(
    r#use: Use,
    environment: &str,
    debug: bool,
    directory: &str,
    options: Options,
) -> Result<Arc<MicroAppKernel<InspectorKernel>>> {
    install();
    declare_program();
    AbstractKernel::with_globals(
        environment,
        debug,
        Kernel::wrap(MicroKernel::new(InspectorKernel {
            classes: Arc::new(classes(r#use)),
            directory: directory.to_owned(),
            project_dir: (r#use == Use::Compile).then(php_project_dir),
            options,
        })),
        Arc::new(Mutex::new(globals())),
    )
}

/// The kernel's globals: `$_SERVER['APP_RUNTIME_MODE']` is `web=1`, so
/// the error pages (the 404 and 405 the tests check) are made by
/// `HtmlErrorRenderer`. Not upstream's: PHPUnit runs in the CLI, where
/// `CliErrorRenderer` (var-dumper's CLI dumper) makes them, and
/// symfony-rs has no constructor for it. The tests check only the
/// status codes of those pages.
fn globals() -> Globals {
    let mut globals = Globals::new();
    globals
        .server
        .insert("APP_RUNTIME_MODE", Value::from("web=1"));
    globals
}
