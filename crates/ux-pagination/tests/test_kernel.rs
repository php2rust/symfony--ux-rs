//! tests/Integration/UXPaginationIntegrationTest.php's
//! `UXPaginationTestKernel` (`FrameworkBundle`, `TwigBundle`,
//! `StimulusBundle`, `TwigComponentBundle`, `LiveComponentBundle` and
//! `UXPaginationBundle`), on the classes PHP declared when
//! `data/kernel.json` was recorded (`scripts/record.sh pagination-kernel`),
//! with the Rust constructors of the classes the kernel's services use.
//! [`kernel_test_case()`] is a `KernelTestCase` whose `getKernelClass()`
//! is `UXPaginationTestKernel`.
//!
//! Upstream: symfony/ux-pagination tests/Integration/UXPaginationIntegrationTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::path::Path;
use std::rc::Rc;
use std::result::Result as StdResult;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Once, PoisonError};
use std::{env, fs, process};

use php_value::{Key, PhpArray, Value, php_array};
use serde_json::Value as Json;
use symfony_cache::dependency_injection as cache_dependency_injection;
use symfony_config::file_locator_object::FileLocatorObject;
use symfony_config::loader::LoaderInterface;
use symfony_config::loader::loader_object::LoaderObject;
use symfony_config::{Error as ConfigError, composer};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, KernelInterface as _, file_locator,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::{
    Error, ErrorKind, env_var_classes, logger_object, recorded_classes, service_locator,
    services_resetter,
};
use symfony_dotenv::Globals;
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_framework_bundle::resources::config::php_files as framework_php_files;
use symfony_framework_bundle::test::{KernelTestCase, KernelTestCaseHooks, TestKernel};
use symfony_framework_bundle::{
    FrameworkBundle, cache_warmer as framework_cache_warmer, command, http_services,
    request_services, routing, secrets, test,
};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_kernel::kernel::Kernel;
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_property_access::dependency_injection as property_access_dependency_injection;
use symfony_property_info::dependency_injection::register_classes as property_info_classes;
use symfony_routing::loader::configurator::{AddTrait, RouteTrait, RoutingConfigurator};
use symfony_routing::loader::php_file_loader::PhpFileLoader as RoutingPhpFileLoader;
use symfony_stimulus_bundle::dependency_injection::service_objects as stimulus_service_objects;
use symfony_stimulus_bundle::stimulus_bundle::StimulusBundle;
use symfony_twig_bridge::service::{ExtensionObject, register_templates};
use symfony_twig_bundle::TwigBundle;
use symfony_ux_live_component::config as live_config;
use symfony_ux_live_component::dependency_injection::service_objects as live_service_objects;
use symfony_ux_live_component::live_component_bundle::LiveComponentBundle;
use symfony_ux_pagination::twig::PaginationExtension;
use symfony_ux_pagination::twig::pagination_extension::PaginationTwigExtension;
use symfony_ux_pagination::ux_pagination_bundle::UxPaginationBundle;
use symfony_ux_twig_component::twig_component_bundle::TwigComponentBundle;
use twig::extension::Extension;

use crate::generated::kernel as templates;
use crate::integration::{kernel_fixtures, kernel_services};

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-pagination-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's copy),
/// which the recording writes as `ROOT/project`. The kernel here has the
/// same one: the cache pools' namespaces hash it (`cache.prefix.seed`).
pub const PHP_PROJECT_DIR: &str = "/tmp/ux-pagination";

/// `UXPaginationTestKernel::class`.
pub const KERNEL_CLASS: &str =
    "Symfony\\UX\\Pagination\\Tests\\Integration\\UXPaginationTestKernel";

/// `TestPaginationController::class`.
pub const TEST_PAGINATION_CONTROLLER: &str =
    "Symfony\\UX\\Pagination\\Tests\\Integration\\TestPaginationController";

/// `NamedPaginatorConsumer::class`.
pub const NAMED_PAGINATOR_CONSUMER: &str =
    "Symfony\\UX\\Pagination\\Tests\\Integration\\NamedPaginatorConsumer";

/// `LivePaginationComponent::class`.
pub const LIVE_PAGINATION_COMPONENT: &str =
    "Symfony\\UX\\Pagination\\Tests\\Fixtures\\LivePaginationComponent";

/// `LiveAutoRoutePaginationComponent::class`.
pub const LIVE_AUTO_ROUTE_PAGINATION_COMPONENT: &str =
    "Symfony\\UX\\Pagination\\Tests\\Fixtures\\LiveAutoRoutePaginationComponent";

/// Makes the package's `templates/` and `tests/Fixtures/templates` in
/// [`PHP_PROJECT_DIR`] (`TwigBundle` adds a loader path only if its
/// directory exists, and the loader reads the files): the bundle's path
/// is the package's checkout, as in upstream's test.
pub fn project_dir() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    copy_dir(
        &manifest.join("templates"),
        &Path::new(PHP_PROJECT_DIR).join("templates"),
    );
    copy_dir(
        &manifest.join("tests/data/templates"),
        &Path::new(PHP_PROJECT_DIR).join("tests/Fixtures/templates"),
    );
    // `__DIR__`, for `__DIR__.'/../Fixtures/templates'`.
    fs::create_dir_all(Path::new(PHP_PROJECT_DIR).join("tests/Integration"))
        .expect("tests/Integration");
}

/// Copies the directory `from` to `to`, recursively.
fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("fixture directory");
    for entry in fs::read_dir(from).expect("fixtures") {
        let entry = entry.expect("fixture");
        let path = entry.path();
        if path.is_dir() {
            copy_dir(&path, &to.join(entry.file_name()));
        } else {
            fs::copy(&path, to.join(entry.file_name())).expect("copy");
        }
    }
}

/// The classes PHP declared, the package's files where PHP had them
/// ([`PHP_PROJECT_DIR`]), with the Rust constructors of the compiler
/// passes the bundles create by class, of the classes the kernel's boot
/// creates and of the services the tests use.
pub fn classes() -> ClassRegistry {
    let classes: Json = serde_json::from_str(
        &DATA["classes"]
            .to_string()
            .replace("ROOT/project", PHP_PROJECT_DIR),
    )
    .expect("classes");
    let mut registry = recorded_classes::registry(&classes, &ROOT);
    event_dispatcher_classes(&mut registry);
    symfony_console_dependency_injection::register_classes(&mut registry);
    env_var_classes::register_classes(&mut registry);
    service_locator::register_classes(&mut registry);
    http_client_classes(&mut registry);
    symfony_twig_bundle::register_classes(&mut registry);
    symfony_ux_twig_component::register_classes(&mut registry);
    symfony_ux_live_component::register_classes(&mut registry);
    symfony_ux_pagination::register_classes(&mut registry);
    property_info_classes(&mut registry);
    // The classes the kernel's boot creates.
    kernel_cache_warmer::register_classes(&mut registry);
    cache_clearer::register_classes(&mut registry);
    debug_handlers_listener::register_classes(&mut registry);
    log::register_classes(&mut registry);
    framework_cache_warmer::register_classes(&mut registry);
    test::register_classes(&mut registry);
    secrets::register_classes(&mut registry);
    cache_dependency_injection::register_classes(&mut registry);
    logger_object::register_classes(&mut registry);
    services_resetter::register_classes(&mut registry);
    // The services of the `twig` service and of the components it renders.
    routing::register_classes(&mut registry);
    request_services::register_classes(&mut registry);
    http_services::register_classes(&mut registry);
    command::register_classes(&mut registry);
    file_locator::register_classes(&mut registry);
    config_run_time::register_classes(&mut registry);
    container_bag_object::register_classes(&mut registry);
    property_access_dependency_injection::register_classes(&mut registry);
    stimulus_service_objects::register_classes(&mut registry);
    live_service_objects::register_classes(&mut registry);
    routing_php_file_loader(&mut registry);
    attribute_extension(&mut registry);
    kernel_fixtures::register(&mut registry);
    kernel_services::register(&mut registry);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    live_service_objects::register_property_info_classes(&mut registry);
    registry
}

/// `Symfony\Component\Routing\Loader\PhpFileLoader`.
const ROUTING_PHP_FILE_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\PhpFileLoader";

/// `new PhpFileLoader($locator, $env)` of the routing, with the Rust port
/// of `LiveComponentBundle`'s route file registered.
fn routing_php_file_loader(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(ROUTING_PHP_FILE_LOADER)
        .map_or_else(
            || ClassMetadata::class(ROUTING_PHP_FILE_LOADER),
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let locator = arguments
                .get(&Key::Int(0))
                .and_then(FileLocatorObject::of)
                .ok_or_else(|| {
                    Error::new(
                        ErrorKind::Other("TypeError".to_owned()),
                        format!("{ROUTING_PHP_FILE_LOADER}::__construct(): Argument #1 ($locator) must be of type Symfony\\Component\\Config\\FileLocatorInterface"),
                    )
                })?;
            let env = arguments
                .get(&Key::Int(1))
                .filter(|v| !v.is_null())
                .map(text);
            let loader = RoutingPhpFileLoader::new(locator, env.as_deref());
            for (url, file) in live_config::routing_php_files() {
                loader.register(&url, file);
            }
            Ok(LoaderObject::value(loader))
        });
    registry.add_class(metadata);
}

/// `Twig\Extension\AttributeExtension`.
const ATTRIBUTE_EXTENSION: &str = "Twig\\Extension\\AttributeExtension";

/// `new AttributeExtension($class)` (`AttributeExtensionPass`), which
/// symfony-rs does not construct: the Twig callables of the
/// `#[AsTwigFunction]` methods of `$class`, here `PaginationExtension`'s
/// `ux_pagination`.
fn attribute_extension(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(ATTRIBUTE_EXTENSION)
        .map_or_else(
            || ClassMetadata::class(ATTRIBUTE_EXTENSION),
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let class = arguments.get(&Key::Int(0)).map_or_else(String::new, text);
            if class != PaginationExtension::CLASS {
                return Err(Error::new(
                    ErrorKind::Other("LogicException".to_owned()),
                    format!("The class \"{class}\" has no Twig attribute callables here."),
                ));
            }
            Ok(ExtensionObject::value(ATTRIBUTE_EXTENSION, || {
                let extension: Rc<dyn Extension> = Rc::new(PaginationTwigExtension);
                Ok(extension)
            }))
        });
    registry.add_class(metadata);
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// The compiled templates (`build.rs`), for the kernel's Twig loader.
pub fn register_kernel_templates() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        register_templates("ux-pagination kernel", || templates::TEMPLATES);
    });
}

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, and the packages only the root's require-dev reaches.
pub fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
    // FrameworkBundle's service files are on disk in PHP's install, where
    // the `AssetMapper` checks of the bundles' prepend() find
    // `Resources/config/asset_mapper.php`; the port embeds them when the
    // extension loads them.
    drop(framework_php_files());
}

/// `final class UXPaginationTestKernel extends Kernel { use
/// MicroKernelTrait; }`.
pub struct UxPaginationTestKernel {
    pub classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for UxPaginationTestKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(PHP_PROJECT_DIR.to_owned())
    }

    /// `sys_get_temp_dir().'/ux_pagination_tests/cache/'.Kernel::VERSION_ID.'/'.$this->environment`.
    fn get_cache_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/cache/{}", *ROOT, kernel.get_environment()))
    }

    /// `sys_get_temp_dir().'/ux_pagination_tests/log/'.Kernel::VERSION_ID`.
    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/log", *ROOT)))
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(Platform::default())),
            Arc::new(TwigBundle::new()),
            Arc::new(StimulusBundle::new()),
            Arc::new(TwigComponentBundle::new()),
            Arc::new(LiveComponentBundle::new()),
            // The root package of upstream's checkout.
            Arc::new(UxPaginationBundle::at(PHP_PROJECT_DIR)),
        ])
    }

    /// `$loader->load(function (ContainerBuilder $container) { ... })`:
    /// the closure, run on the container.
    fn register_container_configuration(
        &self,
        kernel: &MicroAppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        let environment = kernel.get_environment();
        let mut container = container.lock().expect("the container is not poisoned");
        if !container.has_definition("kernel") {
            container
                .register("kernel", Some(KERNEL_CLASS))?
                .add_tag("controller.service_arguments", PhpArray::new())
                .set_autoconfigured(true)
                .set_synthetic(true)
                .set_public(true);
        }
        container
            .get_definition("kernel")?
            .add_tag("routing.route_loader", PhpArray::new());
        container.load_from_extension(
            "framework",
            Some(php_array![
                "secret" => "test-secret",
                "test" => true,
                "http_method_override" => false,
                "handle_all_throwables" => true,
                "php_errors" => php_array!["log" => true],
                "router" => php_array![
                    "resource" => "kernel::loadRoutes",
                    "type" => "service",
                ],
                "translator" => if environment == "no_translator" {
                    php_array!["enabled" => false]
                } else {
                    php_array!["fallbacks" => php_array![0 => "en"]]
                },
            ]),
        )?;
        container.load_from_extension(
            "twig_component",
            Some(php_array![
                "defaults" => PhpArray::new(),
                "anonymous_template_directory" => "components/",
            ]),
        )?;
        container.load_from_extension(
            "twig",
            Some(php_array![
                "default_path" => format!("{PHP_PROJECT_DIR}/tests/Integration/../Fixtures/templates"),
            ]),
        )?;
        let mut pagination_config = php_array![
            "items_per_page" => 30,
            "page_parameter" => "page",
            "paginators" => php_array![
                "blog" => php_array![
                    "items_per_page" => 12,
                    "page_parameter" => "p",
                    "navigation" => php_array![
                        "mode" => "fixed",
                        "size" => 2,
                    ],
                ],
            ],
        ];
        if environment == "bootstrap_theme" {
            pagination_config.insert(
                "theme",
                Value::from("@UXPagination/theme/bootstrap.html.twig"),
            );
        }
        container.load_from_extension("ux_pagination", Some(pagination_config))?;
        container
            .register(TEST_PAGINATION_CONTROLLER, None)?
            .set_autoconfigured(true)
            .set_autowired(true)
            .set_public(true)
            .add_tag("controller.service_arguments", PhpArray::new());
        container
            .register(NAMED_PAGINATOR_CONSUMER, None)?
            .set_autowired(true)
            .set_public(true);
        container
            .register(LIVE_PAGINATION_COMPONENT, None)?
            .set_autoconfigured(true)
            .set_autowired(true);
        container
            .register(LIVE_AUTO_ROUTE_PAGINATION_COMPONENT, None)?
            .set_autoconfigured(true)
            .set_autowired(true);
        drop(container);
        Ok(())
    }

    fn configure_routes(
        &self,
        _kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> StdResult<(), ConfigError> {
        routes
            .add(
                "ux_pagination_test_controller",
                "/_ux-pagination/controller",
            )?
            .controller(format!("{TEST_PAGINATION_CONTROLLER}::__invoke").as_str())?;
        routes.add("ux_pagination_test_products", "/products")?;
        routes
            .import(
                "@LiveComponentBundle/config/routes.php",
                None,
                false,
                &Value::Null,
            )?
            .prefix("/_components", true)?;
        Ok(())
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `new UXPaginationTestKernel($environment, $debug)`, after
/// [`install()`] and [`project_dir()`].
fn kernel(environment: &str, debug: bool, globals: Arc<Mutex<Globals>>) -> Result<TestKernel> {
    install();
    project_dir();
    register_kernel_templates();
    let kernel: TestKernel = AbstractKernel::with_globals(
        environment,
        debug,
        Kernel::wrap(MicroKernel::new(UxPaginationTestKernel {
            classes: Arc::new(classes()),
        })),
        globals,
    )?;
    Ok(kernel)
}

/// `UXPaginationIntegrationTest`'s `getKernelClass()`.
pub struct Hooks(pub &'static str, Arc<Mutex<Globals>>);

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
    ) -> Option<Result<TestKernel>> {
        (class == KERNEL_CLASS).then(|| kernel(environment, debug, Arc::clone(&self.1)))
    }
}

/// The `KernelTestCase` of the test class `class`.
pub fn kernel_test_case(class: &'static str) -> KernelTestCase<Hooks> {
    let globals = Arc::new(Mutex::new(Globals::new()));
    KernelTestCase::with_globals(Hooks(class, Arc::clone(&globals)), globals)
}

/// One booted kernel at a time: the kernels share [`PHP_PROJECT_DIR`]
/// and their cache directories, as PHPUnit runs one test at a time.
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    // a test that failed holding the lock leaves nothing to undo
    #[expect(
        clippy::disallowed_methods,
        reason = "a failed test leaves nothing to undo"
    )]
    let guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    guard
}
