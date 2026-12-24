//! tests/Fixtures/Kernel.php, with all its bundles (Doctrine and Foundry
//! included), on
//! the classes PHP declared when `data/kernel.json` was recorded
//! (`scripts/record.sh live-component-kernel`, whose
//! `lib/live_component_kernel.php` is the kernel), with the Rust
//! constructors of the classes the kernel's services use.
//! [`kernel_test_case()`] is a `KernelTestCase` (`KERNEL_CLASS` is
//! upstream's `Kernel`).
//!
//! Upstream: symfony/ux-live-component tests/Fixtures/Kernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::result::Result as StdResult;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Once, PoisonError};
use std::{env, fs, iter, process};

use doctrine_bundle::DoctrineBundle;
use foundry::ZenstruckFoundryBundle;
use php_value::{Key, PhpArray, PhpObject, Thrown, Value, php_array};
use serde_json::Value as Json;
use symfony_cache::{
    NullAdapter, PhpArrayAdapter, dependency_injection as cache_dependency_injection,
};
use symfony_config::file_locator_object::FileLocatorObject;
use symfony_config::loader::LoaderInterface;
use symfony_config::loader::loader_object::LoaderObject;
use symfony_config::{Error as ConfigError, composer};
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::argument::rewindable_generator::Generator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, file_locator,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::services_resetter::{SERVICES_RESETTER_CLASS, ServicesResetter};
use symfony_dependency_injection::{
    Error, ErrorKind, env_var_classes, logger_object, recorded_classes, service_locator,
};
use symfony_doctrine_bridge::test::recorded_classes as doctrine_recorded_classes;
use symfony_dotenv::Globals;
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_framework_bundle::resources::config::php_files as framework_php_files;
use symfony_framework_bundle::test::{
    KernelTestCase, KernelTestCaseHooks, TestContainer, TestKernel as BootedKernel,
};
use symfony_framework_bundle::{
    FrameworkBundle, cache_warmer as framework_cache_warmer, command, http_services,
    request_services, routing, secrets, test,
};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_kernel::kernel::Kernel;
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_mime::dependency_injection::register_classes as mime_classes;
use symfony_property_access::dependency_injection as property_access_dependency_injection;
use symfony_property_info::dependency_injection::register_classes as property_info_classes;
use symfony_routing::loader::configurator::{AddTrait, RouteTrait, RoutingConfigurator};
use symfony_routing::loader::php_file_loader::PhpFileLoader as RoutingPhpFileLoader;
use symfony_security_bundle::SecurityBundle;
use symfony_stimulus_bundle::dependency_injection::service_objects as stimulus_service_objects;
use symfony_stimulus_bundle::stimulus_bundle::StimulusBundle;
use symfony_twig_bridge::service::{ExtensionObject, register_templates};
use symfony_twig_bundle::TwigBundle;
use symfony_ux_live_component::config as live_config;
use symfony_ux_live_component::dependency_injection::live_component_extension::TEMPLATES_MAP_FILENAME;
use symfony_ux_live_component::dependency_injection::service_objects as live_service_objects;
use symfony_ux_live_component::live_component_bundle::LiveComponentBundle;
use symfony_ux_live_component::twig::TemplateCacheWarmer;
use symfony_ux_twig_component::twig_component_bundle::TwigComponentBundle;
use twig::extension::Extension;

use crate::foundry::register_classes as factory_classes;
use crate::generated::fixtures;
use crate::testing_deterministic_id_twig_extension::TestingDeterministicIdTwigExtension;
use crate::{fixture_normalizers, kernel_components, kernel_services};

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!(
        "symfony-ux-live-component-kernel-{}",
        process::id()
    ));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's copy),
/// which the recording writes as `ROOT/project`. The kernel here has the
/// same one: the cache pools' namespaces hash it (`cache.prefix.seed`).
pub const PHP_PROJECT_DIR: &str = "/tmp/ux-live-component";

/// The fixture components' namespace and directory (`__NAMESPACE__.'\\Component\\'`
/// and `__DIR__.'/Component'`).
const COMPONENT_NAMESPACE: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\";
const FIXTURES: &str = "tests/Fixtures";

/// phpunit.dist.xml's `DATABASE_URL`.
const DATABASE_URL: &str = "sqlite:///%kernel.project_dir%/var/data.db";

/// The serializer normalizers the kernel defines as services.
const MONEY_NORMALIZER: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Serializer\\MoneyNormalizer";
const ENTITY2_NORMALIZER: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Serializer\\Entity2Normalizer";

/// `InMemoryUser::class`.
const IN_MEMORY_USER: &str = "Symfony\\Component\\Security\\Core\\User\\InMemoryUser";

/// `Kernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Kernel";

/// Makes the package's `templates/` and `tests/Fixtures` in
/// [`PHP_PROJECT_DIR`]: the templates
/// (`TwigBundle` adds its loader path only if the directory exists), and
/// an empty file for each fixture component's PHP file, which the
/// services' `load()` finds by glob (the classes themselves are the
/// recorded ones).
pub fn project_dir() {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/templates");
    let to = Path::new(PHP_PROJECT_DIR).join(FIXTURES);
    copy_dir(&from, &to.join("templates"));
    // The package's templates (`@LiveComponent/...`).
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("templates"),
        &Path::new(PHP_PROJECT_DIR).join("templates"),
    );
    // The PHP files of the fixture classes (empty: their contents are the
    // recorded classes), for the service `load()` of `Component/` and the
    // mapping directory of `Entity/`.
    for file in fixture_files() {
        let path = to.join(file);
        fs::create_dir_all(path.parent().expect("fixture directory")).expect("fixture directory");
        fs::write(path, b"").expect("fixture file");
    }
    // The XML mapping of `Dto/` (`tests/Fixtures/config/doctrine`).
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/doctrine"),
        &to.join("config/doctrine"),
    );
    // The routing `PhpFileLoader` runs the Rust port of the route file.
    let routes = live_routes_file();
    fs::create_dir_all(Path::new(&routes).parent().expect("config")).expect("config");
    fs::write(&routes, b"").expect("routes.php");
}

/// The PHP files in `tests/Fixtures`, relative to it: the files of the
/// classes PHP declared there, and the excluded components.
fn fixture_files() -> Vec<String> {
    let prefix = format!("ROOT/project/{FIXTURES}/");
    let mut files: Vec<String> = DATA["classes"]
        .as_array()
        .expect("classes")
        .iter()
        .filter_map(|class| class["file"].as_str())
        .filter_map(|file| file.strip_prefix(&prefix))
        .map(str::to_owned)
        .collect();
    files.extend(
        DATA["excluded"]
            .as_array()
            .expect("excluded")
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_owned),
    );
    files.sort();
    files.dedup();
    files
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
    // The entity and DTO classes the ORM reflects, with their mapping
    // attributes.
    doctrine_recorded_classes::declare(
        &serde_json::json!({ "classes": DATA["orm_classes"] })
            .to_string()
            .replace("ROOT/project", PHP_PROJECT_DIR),
    )
    .expect("orm classes");
    event_dispatcher_classes(&mut registry);
    symfony_console_dependency_injection::register_classes(&mut registry);
    env_var_classes::register_classes(&mut registry);
    service_locator::register_classes(&mut registry);
    http_client_classes(&mut registry);
    symfony_twig_bundle::register_classes(&mut registry);
    symfony_ux_twig_component::register_classes(&mut registry);
    symfony_ux_live_component::register_classes(&mut registry);
    mime_classes(&mut registry);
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
    services_resetter(&mut registry);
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
    testing_deterministic_id_twig_extension(&mut registry);
    import_map_extension(&mut registry);
    kernel_components::register(&mut registry);
    routing_php_file_loader(&mut registry);
    kernel_services::register(&mut registry);
    fixture_normalizers::register(&mut registry);
    factory_classes(&mut registry);
    template_cache_warmer(&mut registry);
    // The form, validator, property-info and property-access services.
    validator_files();
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    // The security services.
    registry.adopt_implementations(&symfony_security_bundle::run_time_classes());
    live_service_objects::register_property_info_classes(&mut registry);
    form_extension_file(&mut registry);
    registry
}

/// `FormExtension` at its `vendor://` path: `TwigBundle` adds the
/// directory of its form themes (`Resources/views/Form`) to the Twig
/// loader, and twig-bridge embeds those themes under `vendor://`.
fn form_extension_file(registry: &mut ClassRegistry) {
    const FORM_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\FormExtension";
    if let Some(class) = registry.class(FORM_EXTENSION) {
        let class = (*class)
            .clone()
            .with_file("vendor://symfony/twig-bridge/Extension/FormExtension.php");
        registry.add_class(class);
    }
}

/// The files of symfony/validator's constraint validators, empty:
/// `validator.php` loads `{validators_dir}/*Validator.php` as services,
/// which globs the directory.
fn validator_files() {
    const DIR: &str = "ROOT/vendor/symfony/validator/Constraints/";
    fs::create_dir_all(DIR.replace("ROOT", &ROOT)).expect("validator dir");
    for file in DATA["classes"]
        .as_array()
        .expect("classes")
        .iter()
        .filter_map(|class| class["file"].as_str())
    {
        if let Some(name) = file.strip_prefix(DIR)
            && !name.contains('/')
        {
            fs::write(file.replace("ROOT", &ROOT), b"").expect("validator file");
        }
    }
}

thread_local! {
    /// Whether the test wrote its own template map
    /// ([`add_template_map`]) since its kernel was created.
    static TEMPLATE_MAP_ADDED: Cell<bool> = const { Cell::new(false) };
}

/// The `TemplateCacheWarmer` service, which keeps a template map that the
/// test wrote: PHP warms the cache only when it builds the container, and
/// a reboot of the kernel (the browser's next request) loads the
/// container from the cache. This port builds the container at each
/// boot.
#[derive(Debug)]
struct TestTemplateCacheWarmer(Value);

impl PhpObject for TestTemplateCacheWarmer {
    fn class(&self) -> &str {
        TemplateCacheWarmer::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0
            .as_object()
            .is_some_and(|inner| inner.instance_of(class))
    }

    fn methods(&self) -> Vec<String> {
        self.0
            .as_object()
            .map_or_else(Vec::new, |inner| inner.methods())
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("warmUp") && TEMPLATE_MAP_ADDED.get() {
            return Some(Ok(Value::Array(PhpArray::new())));
        }
        self.0.as_object()?.call_method(name, arguments)
    }
}

fn template_cache_warmer(registry: &mut ClassRegistry) {
    let Some(class) = registry.class(TemplateCacheWarmer::CLASS) else {
        return;
    };
    let mut class = (*class).clone();
    let Some(constructor) = class.constructor.take() else {
        return;
    };
    let class = class.with_constructor(move |arguments| {
        let warmer = constructor.call(arguments)?;
        Ok(Value::Object(Arc::new(TestTemplateCacheWarmer(warmer))))
    });
    registry.add_class(class);
}

/// `LiveComponentBundle`'s route file, where the kernel's
/// `@LiveComponentBundle/config/routes.php` import finds it (the bundle's
/// path is [`PHP_PROJECT_DIR`]).
fn live_routes_file() -> String {
    format!("{PHP_PROJECT_DIR}/config/routes.php")
}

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
            for (_, file) in live_config::routing_php_files() {
                loader.register(&live_routes_file(), file);
            }
            Ok(LoaderObject::value(loader))
        });
    registry.add_class(metadata);
}

/// `Symfony\Component\Routing\Loader\PhpFileLoader`.
const ROUTING_PHP_FILE_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\PhpFileLoader";

/// `new ServicesResetter($resettableServices, $resetMethods)`, which
/// symfony-rs does not register yet: the services are the container's
/// `RewindableGenerator`, read again on each `reset()`.
fn services_resetter(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(SERVICES_RESETTER_CLASS)
        .map_or_else(
            || ClassMetadata::class(SERVICES_RESETTER_CLASS),
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let services = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
            let counted = services.clone();
            let generator = RewindableGenerator::with_count_callback(
                move || -> Generator {
                    match &services {
                        Value::Object(o) => o.downcast_ref::<RewindableGenerator>().map_or_else(
                            || Box::new(iter::empty()) as Generator,
                            RewindableGenerator::get_iterator,
                        ),
                        _ => Box::new(iter::empty()),
                    }
                },
                move || match &counted {
                    Value::Object(o) => o
                        .downcast_ref::<RewindableGenerator>()
                        .map_or(Ok(0), RewindableGenerator::count),
                    _ => Ok(0),
                },
            );
            let methods = match arguments.get(&Key::Int(1)) {
                Some(Value::Array(methods)) => methods
                    .iter()
                    .map(|(id, methods)| {
                        let list = match methods {
                            Value::Array(list) => list.values().map(text).collect(),
                            other => vec![text(other)],
                        };
                        (text(&id.to_value()), list)
                    })
                    .collect(),
                _ => Vec::new(),
            };
            Ok(ServicesResetter::new(generator, methods, None).into_value())
        });
    registry.add_class(metadata);
}

/// `TestingDeterministicIdTwigExtension::class`.
const TESTING_EXTENSION: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\TestingDeterministicIdTwigExtension";

/// `new TestingDeterministicIdTwigExtension($idCalculator)`: its
/// function reads the calculator of the test.
fn testing_deterministic_id_twig_extension(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(TESTING_EXTENSION)
        .map_or_else(|| ClassMetadata::class(TESTING_EXTENSION), |c| (*c).clone())
        .with_constructor(|_| {
            Ok(ExtensionObject::value(TESTING_EXTENSION, || {
                let extension: Rc<dyn Extension> = Rc::new(TestingDeterministicIdTwigExtension);
                Ok(extension)
            }))
        });
    registry.add_class(metadata);
}

/// `Symfony\Bridge\Twig\Extension\ImportMapExtension`.
const IMPORT_MAP_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\ImportMapExtension";

/// twig-bridge's `ImportMapExtension`, which symfony-rs has not ported:
/// an extension without callables, as no fixture template calls
/// `importmap()`.
struct ImportMapExtension;

impl Extension for ImportMapExtension {
    fn name(&self) -> &'static str {
        IMPORT_MAP_EXTENSION
    }
}

/// `new ImportMapExtension()` (asset-mapper is installed).
fn import_map_extension(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(IMPORT_MAP_EXTENSION)
        .map_or_else(
            || ClassMetadata::class(IMPORT_MAP_EXTENSION),
            |c| (*c).clone(),
        )
        .with_constructor(|_| {
            Ok(ExtensionObject::value(IMPORT_MAP_EXTENSION, || {
                let extension: Rc<dyn Extension> = Rc::new(ImportMapExtension);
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
        register_templates("ux-live-component kernel", || fixtures::TEMPLATES);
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
    // the `AssetMapper` checks of LiveComponentExtension::prepend() and
    // StimulusExtension::prepend() find `Resources/config/asset_mapper.php`;
    // the port embeds them when the extension loads them.
    drop(framework_php_files());
}

/// The anonymous compiler pass of `Kernel::build()`.
struct RemovePdoSessionHandlerSchemaListenerPass;

impl CompilerPassInterface for RemovePdoSessionHandlerSchemaListenerPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface@anonymous"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        container.remove_definition("doctrine.orm.listeners.pdo_session_handler_schema_listener");
        Ok(())
    }
}

/// `final class Kernel extends BaseKernel { use MicroKernelTrait; }`.
pub struct TestKernel {
    pub classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for TestKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    /// The PHP extensions of the recording (`FrameworkExtension` enables
    /// sessions only with the session extension).
    fn platform(&self) -> Platform {
        Platform {
            extensions: DATA["extensions"]
                .as_array()
                .expect("extensions")
                .iter()
                .filter_map(|e| e.as_str().map(str::to_owned))
                .collect(),
            ..Platform::default()
        }
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(PHP_PROJECT_DIR.to_owned())
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(self.platform())),
            Arc::new(TwigBundle::new()),
            Arc::new(DoctrineBundle::new()),
            Arc::new(SecurityBundle::new()),
            Arc::new(TwigComponentBundle::new()),
            // The root package of upstream's install.
            Arc::new(LiveComponentBundle::at(PHP_PROJECT_DIR)),
            Arc::new(StimulusBundle::new()),
            Arc::new(ZenstruckFoundryBundle::bundle()),
        ])
    }

    fn build(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        // workaround https://github.com/symfony/symfony/issues/50322
        container.add_compiler_pass(
            Pass::new(RemovePdoSessionHandlerSchemaListenerPass),
            PassType::BeforeOptimization,
            1,
        )?;
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "upstream's Kernel::configureContainer()"
    )]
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
                "csrf_protection" => php_array!["enabled" => false],
                "secret" => "S3CRET",
                "test" => true,
                "router" => php_array!["utf8" => true],
                "secrets" => false,
                "http_method_override" => false,
                "property_info" => php_array![
                    "enabled" => true,
                    "with_constructor_extractor" => false,
                ],
                "php_errors" => php_array!["log" => true],
                "handle_all_throwables" => true,
                "session" => php_array![
                    "storage_factory_id" => "session.storage.factory.mock_file",
                    "cookie_secure" => "auto",
                    "cookie_samesite" => "lax",
                    "handler_id" => Value::Null,
                ],
            ],
            false,
        )?;

        container.extension(
            "twig",
            php_array!["default_path" => "%kernel.project_dir%/tests/Fixtures/templates"],
            false,
        )?;

        container.extension(
            "security",
            php_array![
                "password_hashers" => php_array![IN_MEMORY_USER => "plaintext"],
                "providers" => php_array![
                    "users" => php_array![
                        "memory" => php_array![
                            "users" => php_array![
                                "kevin" => php_array![
                                    "password" => "pass",
                                    "roles" => php_array![0 => "ROLE_USER"],
                                ],
                            ],
                        ],
                    ],
                ],
                "firewalls" => php_array!["main" => php_array!["lazy" => true]],
            ],
            false,
        )?;

        container.extension(
            "twig_component",
            php_array![
                "defaults" => php_array![COMPONENT_NAMESPACE => "components/"],
                "anonymous_template_directory" => "components/",
            ],
            false,
        )?;

        // zenstruck/foundry 2.17.1 is installed: upstream's version check
        // sets `$doctrineConfig['persistence']['flush_once']`, which the
        // configuration below then replaces.
        container.extension("zenstruck_foundry", PhpArray::new(), false)?;

        // Upstream's __DIR__: the package's tests/Fixtures.
        let fixtures = format!("{PHP_PROJECT_DIR}/{FIXTURES}");

        // doctrine/doctrine-bundle 3.4.2 is installed: only the
        // `enable_native_lazy_objects` branch applies.
        container.extension(
            "doctrine",
            php_array![
                "dbal" => php_array!["url" => "%env(resolve:DATABASE_URL)%"],
                "orm" => php_array![
                    "validate_xml_mapping" => true,
                    "auto_mapping" => true,
                    "mappings" => php_array![
                        "Default" => php_array![
                            "is_bundle" => false,
                            "type" => "attribute",
                            "dir" => "%kernel.project_dir%/tests/Fixtures/Entity",
                            "prefix" => "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity",
                            "alias" => "Default",
                        ],
                        "XML" => php_array![
                            "is_bundle" => false,
                            "type" => "xml",
                            "dir" => "%kernel.project_dir%/tests/Fixtures/config/doctrine",
                            "prefix" => "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto",
                            "alias" => "XML",
                        ],
                    ],
                    "enable_native_lazy_objects" => true,
                ],
            ],
            false,
        )?;
        let excluded: Vec<String> = DATA["excluded"]
            .as_array()
            .expect("excluded")
            .iter()
            .filter_map(Json::as_str)
            .map(|file| format!("{fixtures}/{file}"))
            .collect();

        let services = container.services()?;
        let _ = services.defaults().autowire(true)?.autoconfigure(true)?;
        // disable logging errors to the console
        services.set(Some("logger"), Some("Psr\\Log\\NullLogger"))?;
        services
            .set(Some(MONEY_NORMALIZER), None)?
            .autoconfigure(true)?
            .autowire(true)?;
        services
            .set(Some(ENTITY2_NORMALIZER), None)?
            .autoconfigure(true)?
            .autowire(true)?;
        drop(
            services
                .load(COMPONENT_NAMESPACE, &format!("{fixtures}/Component"))
                .exclude(excluded),
        );
        services
            .set(
                Some("Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\TestingDeterministicIdTwigExtension"),
                None,
            )?
            .args(php_array![service(
                "ux.live_component.deterministic_id_calculator"
            )])?;
        services
            .set(
                Some("some_service_id"),
                Some("Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\Component1"),
            )?
            .tag("twig.component", php_array!["live" => true])?;
        Ok(())
    }

    fn configure_routes(
        &self,
        _kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> StdResult<(), ConfigError> {
        routes
            .import(
                "@LiveComponentBundle/config/routes.php",
                None,
                false,
                &Value::Null,
            )?
            .prefix("/_components", true)?;

        routes
            .add("template", "/render-template/{template}")?
            .controller("kernel::renderTemplate")?;
        routes
            .add(
                "render_namespaced_template",
                "/render-namespaced-template/{template}",
            )?
            .controller("kernel::renderNamespacedTemplate")?;
        routes.add("homepage", "/")?.controller("kernel::index")?;
        routes
            .add(
                "alternate_live_route",
                "/alt/{_live_component}/{_live_action}",
            )?
            .defaults(&php_array!["_live_action" => "get"])?;
        routes
            .add(
                "localized_route",
                "/locale/{_locale}/{_live_component}/{_live_action}",
            )?
            .defaults(&php_array!["_live_action" => "get"])?;
        routes
            .add("route_with_prop", "/route_with_prop/{pathProp}")?
            .methods(&["GET"])?
            .requirements(&php_array!["pathProp" => "\\w+"])?;
        routes
            .add(
                "route_with_alias_prop",
                "/route_with_alias_prop/{pathAlias}",
            )?
            .requirements(&php_array!["pathAlias" => "\\w+"])?;
        routes
            .add(
                "route_with_two_props",
                "/route_with_two_props/{pathProp}/{pathAlias}",
            )?
            .methods(&["GET"])?
            .requirements(&php_array!["pathProp" => "\\w+", "pathAlias" => "\\w+"])?;
        routes
            .add(
                "route_with_two_path_params_but_one_prop",
                "/route_with_two_path_params_but_one_prop/{pathProp}/{id}",
            )?
            .methods(&["GET"])?
            .requirements(&php_array!["pathProp" => "\\w+", "id" => "\\d+"])?;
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

/// `new Kernel($environment, $debug)`, after [`install()`] and
/// [`project_dir()`].
fn kernel(environment: &str, debug: bool, globals: Arc<Mutex<Globals>>) -> Result<BootedKernel> {
    install();
    project_dir();
    register_kernel_templates();
    let kernel: BootedKernel = AbstractKernel::with_globals(
        environment,
        debug,
        Kernel::wrap(MicroKernel::new(TestKernel {
            classes: Arc::new(classes()),
        })),
        globals,
    )?;
    Ok(kernel)
}

/// A test class that extends `KernelTestCase`, with `KERNEL_CLASS` set
/// to `Kernel` (upstream's phpunit.xml.dist).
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
    ) -> Option<Result<BootedKernel>> {
        (class == KERNEL_CLASS).then(|| kernel(environment, debug, Arc::clone(&self.1)))
    }
}

/// The `KernelTestCase` of the test class `class`.
pub fn kernel_test_case(class: &'static str) -> KernelTestCase<Hooks> {
    TEMPLATE_MAP_ADDED.set(false);
    let mut php_globals = Globals::new();
    // phpunit.dist.xml's `<env name="DATABASE_URL" .../>`: `$_ENV` and
    // `putenv()`.
    php_globals
        .env
        .insert("DATABASE_URL", Value::from(DATABASE_URL));
    php_globals.putenv(format!("DATABASE_URL={DATABASE_URL}").as_bytes());
    let globals = Arc::new(Mutex::new(php_globals));
    KernelTestCase::with_globals(Hooks(class, Arc::clone(&globals)), globals)
}

/// One booted kernel at a time: the kernels share [`PHP_PROJECT_DIR`]
/// and its cache directory, as PHPUnit runs one test at a time.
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

/// `LiveComponentTestHelper::addTemplateMap($obscuredName,
/// $templateName)`: the template map file of the booted kernel.
///
/// # Errors
///
/// When the container has no `kernel.cache_dir`.
pub fn add_template_map(
    container: &TestContainer,
    obscured_name: &str,
    template_name: &str,
) -> Result<()> {
    let cache_dir = text(&container.get_parameter("kernel.cache_dir")?);
    let file = format!("{cache_dir}/{TEMPLATES_MAP_FILENAME}");
    TEMPLATE_MAP_ADDED.set(true);
    let mut map = PhpArray::new();
    map.insert(obscured_name, Value::from(template_name));
    let mut values = PhpArray::new();
    values.insert("map", Value::Array(map));
    PhpArrayAdapter::create(file.as_str(), NullAdapter::new())
        .warm_up(&values)
        .expect("template map");
    Ok(())
}
