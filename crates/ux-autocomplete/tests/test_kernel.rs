//! tests/Fixtures/Kernel.php, with its bundles but `MakerBundle` (no test
//! uses it; symfony/maker-bundle has no Rust port), on the classes PHP
//! declared when `data/kernel.json` was recorded (`scripts/record.sh
//! autocomplete-kernel`, whose `lib/autocomplete_kernel.php` is the
//! kernel), with the Rust constructors of the classes the kernel's
//! services use. [`kernel_test_case()`] is a `KernelTestCase`
//! (`KERNEL_CLASS` is upstream's `Kernel`).
//!
//! `disableForms()`: PHPUnit runs the tests of a kernel without forms
//! (`WiringTest`, `AutocompleteResultsExecutorTest`) after the functional
//! tests, and that kernel loads the container they left in the cache
//! directory (its compilation alone throws: the fixture form types'
//! autocompleters need `form.factory`; `kernel.json`'s "errors" and
//! `cached_no_forms` record both). This port builds the container at each
//! boot, so [`TestKernel::forms`] is what the cached container has.
//!
//! Upstream: symfony/ux-autocomplete tests/Fixtures/Kernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::path::Path;
use std::result::Result as StdResult;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Once, PoisonError};
use std::{env, fs, iter, process};

use doctrine_bundle::DoctrineBundle;
use foundry::ZenstruckFoundryBundle;
use php_value::reflection::{ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, Visibility};
use php_value::{Key, PhpArray, Value, php_array};
use serde_json::Value as Json;
use symfony_config::file_locator_object::FileLocatorObject;
use symfony_config::loader::LoaderInterface;
use symfony_config::loader::loader_object::LoaderObject;
use symfony_config::{Error as ConfigError, composer};
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::argument::rewindable_generator::Generator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{AbstractKernel, BundleClasses, BundleInterface};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::services_resetter::{SERVICES_RESETTER_CLASS, ServicesResetter};
use symfony_dependency_injection::{
    Error, ErrorKind, Reference, env_var_classes, recorded_classes, service_locator,
};
use symfony_doctrine_bridge::test::recorded_classes as doctrine_recorded_classes;
use symfony_dotenv::Globals;
use symfony_finder::fs::realpath;
use symfony_form::dependency_injection::services::form_type_extension_value;
use symfony_form::extension::validator::types::upload_validator_extension::UploadValidatorExtension;
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_framework_bundle::resources::config::php_files as framework_php_files;
use symfony_framework_bundle::test::{
    KernelTestCase, KernelTestCaseHooks, TestKernel as BootedKernel,
};
use symfony_http_kernel::kernel::Kernel;
use symfony_routing::loader::configurator::{AddTrait, RouteTrait, RoutingConfigurator};
use symfony_routing::loader::php_file_loader::PhpFileLoader as RoutingPhpFileLoader;
use symfony_security_bundle::SecurityBundle;
use symfony_translation_contracts::translator_object::TranslatorObject;
use symfony_twig_bridge::service as twig_bridge_service;
use symfony_twig_bundle::TwigBundle;
use symfony_type_info::class_table;
use symfony_ux_autocomplete::AutocompleteBundle;
use symfony_ux_autocomplete::config::routes::routes_php;
use symfony_ux_autocomplete::dependency_injection::autocomplete_form_type_pass::{
    AUTOCOMPLETER_TAG, ENTITY_AUTOCOMPLETER_TAG,
};
use symfony_ux_autocomplete::dependency_injection::service_objects;

use crate::{fixtures, generated, kernel_services};

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-autocomplete-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's copy),
/// which the recording writes as `ROOT/project`. The kernel here has the
/// same one: the cache pools' namespaces hash it (`cache.prefix.seed`).
pub const PHP_PROJECT_DIR: &str = "/tmp/ux-autocomplete";

/// The directory of the root package's bundle: `realpath()` of
/// [`PHP_PROJECT_DIR`], as the kernel's `kernel.project_dir` is (on Windows
/// it has a drive), so the bundle is in the project directory.
fn bundle_dir() -> String {
    realpath(PHP_PROJECT_DIR.as_bytes()).map_or_else(
        || PHP_PROJECT_DIR.to_owned(),
        |real| String::from_utf8_lossy(&real).into_owned(),
    )
}

/// upstream's `tests/Fixtures`, relative to the project directory.
const FIXTURES: &str = "tests/Fixtures";

/// The fixtures' namespace (`__NAMESPACE__.'\\'`).
const FIXTURES_NAMESPACE: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\";

/// `PasswordAuthenticatedUserInterface::class`.
const PASSWORD_AUTHENTICATED_USER: &str =
    "Symfony\\Component\\Security\\Core\\User\\PasswordAuthenticatedUserInterface";

/// `Kernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Kernel";

/// Makes the package in [`PHP_PROJECT_DIR`]: its templates and
/// translations (`TwigBundle` and the translator read the bundle's
/// directories), the fixture templates and translations, an empty route
/// file (the routing `PhpFileLoader` runs its Rust port) and an empty file
/// for each fixture class's PHP file, which the services' `load()` finds
/// by glob (the classes themselves are the recorded ones).
pub fn project_dir() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let project = Path::new(PHP_PROJECT_DIR);
    copy_dir(&crate_dir.join("templates"), &project.join("templates"));
    copy_dir(
        &crate_dir.join("translations"),
        &project.join("translations"),
    );
    let fixtures = project.join(FIXTURES);
    copy_dir(
        &crate_dir.join("tests/fixtures/templates"),
        &fixtures.join("templates"),
    );
    copy_dir(
        &crate_dir.join("tests/fixtures/translations"),
        &fixtures.join("translations"),
    );
    for file in fixture_files() {
        let path = fixtures.join(file);
        fs::create_dir_all(path.parent().expect("fixture directory")).expect("fixture directory");
        fs::write(path, b"").expect("fixture file");
    }
    let routes = routes_file();
    fs::create_dir_all(Path::new(&routes).parent().expect("config")).expect("config");
    fs::write(&routes, b"").expect("routes.php");
    vendor_translations();
}

/// The translation files of symfony/form and symfony/security-core in
/// the vendor directory, which the translator lists from their
/// directories (`Resources/translations`, next to the classes' files):
/// the English ones with their recorded contents, the others empty (the
/// translator reads only the locale `en`).
fn vendor_translations() {
    for (file, contents) in DATA["vendor_translations"]
        .as_object()
        .expect("vendor_translations")
    {
        let path = file.replace("ROOT", &ROOT);
        let path = Path::new(&path);
        fs::create_dir_all(path.parent().expect("translations")).expect("translations");
        fs::write(path, contents.as_str().expect("contents")).expect("translation file");
    }
}

/// The PHP files in `tests/Fixtures`, relative to it: the files of the
/// classes PHP declared there, and upstream's `Kernel.php` (excluded
/// from the services).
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
    files.push("Kernel.php".to_owned());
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

/// The fixture entities' methods and properties, as the property
/// accessor reflects them: an entity object does not carry its class, so
/// `getName()` (which initializes a lazy ghost) is found here.
fn declare_entity_reflection() {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        for class in DATA["orm_classes"].as_array().into_iter().flatten() {
            let name = class["name"].as_str().expect("class name");
            if !name.starts_with("Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Entity\\") {
                continue;
            }
            let mut info = ClassInfo::new(name);
            for method in class["methods"].as_array().into_iter().flatten() {
                let mut method_info = MethodInfo::new(method["name"].as_str().expect("name"));
                method_info.visibility = visibility(&method["visibility"]);
                // the recording gives the number of required parameters
                for index in 0..method["required"].as_u64().unwrap_or(0) {
                    method_info
                        .parameters
                        .push(ParameterInfo::new(&format!("arg{index}")));
                }
                info = info.method(method_info);
            }
            for property in class["properties"].as_array().into_iter().flatten() {
                let property_info = PropertyInfo::new(property["name"].as_str().expect("name"))
                    .visibility(visibility(&property["visibility"]));
                info = info.property(property_info);
            }
            class_table::declare_class(info);
        }
    });
}

/// A recorded `visibility`.
fn visibility(json: &Json) -> Visibility {
    match json.as_str() {
        Some("private") => Visibility::Private,
        Some("protected") => Visibility::Protected,
        _ => Visibility::Public,
    }
}

/// `new UploadValidatorExtension($translator, $translationDomain)`:
/// symfony-rs ports the extension, but registers no constructor for it
/// (its form services refuse a translator).
fn upload_validator_extension(registry: &mut ClassRegistry) {
    let Some(class) = registry.class(UploadValidatorExtension::CLASS) else {
        return;
    };
    let class = ClassMetadata::clone(&class).with_constructor(|arguments| {
        let translator = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
        let translator = TranslatorObject::of(&translator).ok_or_else(|| {
            Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{}::__construct(): Argument #1 ($translator) must be of type Symfony\\Contracts\\Translation\\TranslatorInterface, {} given",
                    UploadValidatorExtension::CLASS,
                    translator.debug_type()
                ),
            )
        })?;
        let domain = arguments
            .get(&Key::Int(1))
            .and_then(Value::to_php_string)
            .map(|domain| domain.to_string_lossy().into_owned());
        Ok(form_type_extension_value(Arc::new(UploadValidatorExtension::new(
            translator, domain,
        ))))
    });
    registry.add_class(class);
}

/// The form classes that take a translator, and its argument's position.
const FORM_TRANSLATOR_ARGUMENTS: [(&str, i64); 7] = [
    (
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType",
        1,
    ),
    (
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType",
        0,
    ),
    (
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\ColorType",
        0,
    ),
    (
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\TransformationFailureExtension",
        0,
    ),
    (
        "Symfony\\Component\\Form\\Extension\\Csrf\\Type\\FormTypeCsrfExtension",
        3,
    ),
    (
        "Symfony\\Component\\Form\\Extension\\Validator\\ViolationMapper\\ViolationMapper",
        1,
    ),
    (
        "Symfony\\Component\\Form\\Extension\\Validator\\Type\\FormTypeValidatorExtension",
        3,
    ),
];

/// The form classes of [`FORM_TRANSLATOR_ARGUMENTS`], made with a `null`
/// translator: symfony-rs's form classes refuse one (translation is not
/// ported for them), and this kernel has a translator for the translated
/// group labels. They translate only their error messages, whose English
/// texts are the same untranslated (`validators` domain).
fn form_without_translator(registry: &mut ClassRegistry) {
    for (name, position) in FORM_TRANSLATOR_ARGUMENTS {
        let Some(class) = registry.class(name) else {
            continue;
        };
        let Some(constructor) = class.constructor.clone() else {
            continue;
        };
        let class = ClassMetadata::clone(&class).with_constructor(move |arguments| {
            let mut arguments = arguments.clone();
            if arguments.get(&Key::Int(position)).is_some() {
                arguments.insert(position, Value::Null);
            }
            if arguments.get(&Key::from("translator")).is_some() {
                arguments.insert("translator", Value::Null);
            }
            constructor.call(&arguments)
        });
        registry.add_class(class);
    }
}

/// The classes PHP declared, the package's files where PHP had them
/// ([`PHP_PROJECT_DIR`]), with the Rust constructors of the classes the
/// kernel's boot creates and of the services the tests use.
pub fn classes() -> ClassRegistry {
    let classes: Json = serde_json::from_str(
        &DATA["classes"]
            .to_string()
            .replace("ROOT/project", PHP_PROJECT_DIR),
    )
    .expect("classes");
    let mut registry = recorded_classes::registry(&classes, &ROOT);
    // The entity classes the ORM reflects, with their mapping attributes.
    doctrine_recorded_classes::declare(
        &serde_json::json!({ "classes": DATA["orm_classes"] })
            .to_string()
            .replace("ROOT/project", PHP_PROJECT_DIR),
    )
    .expect("orm classes");
    declare_entity_reflection();
    services_resetter(&mut registry);
    kernel_services::register(&mut registry);
    env_var_classes::register_classes(&mut registry);
    service_locator::register_classes(&mut registry);
    routing_php_file_loader(&mut registry);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    registry.adopt_implementations(&symfony_security_bundle::run_time_classes());
    symfony_twig_bundle::register_classes(&mut registry);
    service_objects::register_classes(&mut registry);
    fixtures::register_classes(&mut registry);
    form_extension_file(&mut registry);
    form_without_translator(&mut registry);
    upload_validator_extension(&mut registry);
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

/// `AutocompleteBundle`'s route file, where the kernel's
/// `@AutocompleteBundle/config/routes.php` import finds it (the bundle's
/// path is [`bundle_dir()`]).
fn routes_file() -> String {
    format!("{}/config/routes.php", bundle_dir())
}

/// `Symfony\Component\Routing\Loader\PhpFileLoader`.
const ROUTING_PHP_FILE_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\PhpFileLoader";

/// `new PhpFileLoader($locator, $env)` of the routing, with the Rust port
/// of `AutocompleteBundle`'s route file registered.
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
            loader.register(&routes_file(), routes_php());
            Ok(LoaderObject::value(loader))
        });
    registry.add_class(metadata);
}

/// `new ServicesResetter($resettableServices, $resetMethods)`: the
/// services are the container's `RewindableGenerator`, read again on
/// each `reset()`.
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

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, the packages only the root's require-dev reaches, and the
/// root package (symfony/ux-autocomplete).
pub fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
    composer::set_root_package("symfony/ux-autocomplete");
    // FrameworkBundle's service files are on disk in PHP's install, where
    // AutocompleteExtension::prepend() finds
    // `Resources/config/asset_mapper.php`; the port embeds them when the
    // extension loads them.
    drop(framework_php_files());
}

/// The anonymous compiler pass of `Kernel::build()`.
struct KernelPass;

impl CompilerPassInterface for KernelPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface@anonymous"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        container.remove_definition("doctrine.orm.listeners.pdo_session_handler_schema_listener");

        if container.has_parameter("doctrine.orm.proxy_dir") {
            // Workaround for `RuntimeException: Unable to create the Doctrine Proxy directory "".`
            container
                .get_definition("doctrine.orm.default_configuration")?
                .add_method_call("setProxyDir", php_array!["%doctrine.orm.proxy_dir%"], false)?;
        }
        Ok(())
    }
}

/// `final class Kernel extends BaseKernel { use MicroKernelTrait; }`.
pub struct TestKernel {
    pub classes: Arc<ClassRegistry>,
    /// `$enableForms`.
    pub forms: bool,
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
            // The root package of upstream's install.
            Arc::new(AutocompleteBundle::at(&bundle_dir())),
            Arc::new(SecurityBundle::new()),
            Arc::new(ZenstruckFoundryBundle::bundle()),
        ])
    }

    fn build(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        // workaround https://github.com/symfony/symfony/issues/50322
        container.add_compiler_pass(Pass::new(KernelPass), PassType::BeforeOptimization, 1)?;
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
                "secret" => "S3CRET",
                "http_method_override" => false,
                "test" => true,
                "router" => php_array!["utf8" => true],
                "secrets" => false,
                "session" => php_array!["storage_factory_id" => "session.storage.factory.mock_file"],
                "form" => php_array!["enabled" => self.forms],
                "translator" => php_array![
                    "default_path" => "%kernel.project_dir%/tests/Fixtures/translations",
                    "fallbacks" => php_array![0 => "en"],
                ],
            ],
            false,
        )?;

        container.extension(
            "twig",
            php_array!["default_path" => "%kernel.project_dir%/tests/Fixtures/templates"],
            false,
        )?;

        container.extension("zenstruck_foundry", PhpArray::new(), false)?;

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
                        "Test" => php_array![
                            "is_bundle" => false,
                            "dir" => "%kernel.project_dir%/tests/Fixtures/Entity",
                            "prefix" => "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Entity",
                            "type" => "attribute",
                            "alias" => "Test",
                        ],
                    ],
                    "enable_native_lazy_objects" => true,
                ],
            ],
            false,
        )?;

        container.extension(
            "security",
            php_array![
                "password_hashers" => php_array![PASSWORD_AUTHENTICATED_USER => "plaintext"],
                "providers" => php_array![
                    "users_in_memory" => php_array![
                        "memory" => php_array![
                            "users" => php_array![
                                "mr_autocompleter" => php_array![
                                    "password" => "symfonypass",
                                    "roles" => php_array![0 => "ROLE_USER"],
                                ],
                            ],
                        ],
                    ],
                ],
                "firewalls" => php_array!["main" => php_array!["http_basic" => true]],
            ],
            false,
        )?;

        // Upstream's __DIR__: the package's tests/Fixtures.
        let fixtures = format!("{PHP_PROJECT_DIR}/{FIXTURES}");

        let services = container.services()?;
        let _ = services.defaults().autowire(true)?.autoconfigure(true)?;
        // disable logging errors to the console
        services.set(Some("logger"), Some("Psr\\Log\\NullLogger"))?;
        drop(
            services
                .load(FIXTURES_NAMESPACE, &fixtures)
                .exclude(vec![format!("{fixtures}/Kernel.php")]),
        );

        for (class, alias) in [
            (fixtures::CUSTOM_PRODUCT_AUTOCOMPLETER, "custom_product"),
            (
                fixtures::CUSTOM_GROUP_BY_PRODUCT_AUTOCOMPLETER,
                "custom_group_by_product",
            ),
            (
                fixtures::CUSTOM_GROUP_BY_TRANSLATED_PRODUCT_AUTOCOMPLETER,
                "custom_group_by_translated_product",
            ),
            (
                fixtures::CUSTOM_ATTRIBUTES_PRODUCT_AUTOCOMPLETER,
                "custom_attributes_product",
            ),
        ] {
            services
                .set(Some(class), None)?
                .public()?
                .arg(1, Reference::new("ux.autocomplete.entity_search_util"))?
                .tag(ENTITY_AUTOCOMPLETER_TAG, php_array!["alias" => alias])?;
        }

        let _ = services
            .alias(
                "public.results_executor",
                "ux.autocomplete.results_executor",
            )?
            .public();

        let _ = services
            .alias(
                "public.ux.autocomplete.make_autocomplete_field",
                "ux.autocomplete.make_autocomplete_field",
            )?
            .public();

        for class in [
            fixtures::CATEGORY_WITH_PROPERTY_NAME_AS_CUSTOM_VALUE,
            fixtures::CATEGORY_WITH_CALLBACK_AS_CUSTOM_VALUE,
        ] {
            services
                .set(Some(class), None)?
                .tag("ux.entity_autocomplete_field", PhpArray::new())?
                .public()?;
        }

        services
            .set(Some(fixtures::IN_MEMORY_COLOR_AUTOCOMPLETER), None)?
            .tag(AUTOCOMPLETER_TAG, php_array!["alias" => "in_memory_colors"])?;
        Ok(())
    }

    fn configure_routes(
        &self,
        _kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> StdResult<(), ConfigError> {
        routes
            .import(
                "@AutocompleteBundle/config/routes.php",
                None,
                false,
                &Value::Null,
            )?
            .prefix("/test/autocomplete", true)?;

        routes
            .add("test_form", "/test-form")?
            .controller("kernel::testForm")?;

        routes
            .add(
                "ux_autocomplete_alternate",
                "/alt/test/autocomplete/{alias}",
            )?
            .controller("ux.autocomplete.entity_autocomplete_controller")?;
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

/// The fixture templates (`build.rs`), for the kernel's Twig loader.
pub fn register_kernel_templates() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        twig_bridge_service::register_templates("ux-autocomplete kernel", || {
            generated::fixtures::TEMPLATES
        });
    });
}

/// `new Kernel($environment, $debug)`, after [`install()`] and
/// [`project_dir()`]; `forms` is `false` after `disableForms()`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "upstream's `new Kernel($environment, $debug)` and `disableForms()`"
)]
fn kernel(
    environment: &str,
    debug: bool,
    forms: bool,
    globals: Arc<Mutex<Globals>>,
) -> Result<BootedKernel> {
    install();
    project_dir();
    register_kernel_templates();
    fixtures::declare();
    let kernel: BootedKernel = AbstractKernel::with_globals(
        environment,
        debug,
        Kernel::wrap(MicroKernel::new(TestKernel {
            classes: Arc::new(classes()),
            forms,
        })),
        globals,
    )?;
    Ok(kernel)
}

/// The globals of a test: phpunit.dist.xml's `<env name="DATABASE_URL"
/// .../>` in `$_ENV` and `putenv()`.
fn globals() -> Arc<Mutex<Globals>> {
    let url = DATA["database_url"].as_str().expect("database_url");
    let mut php_globals = Globals::new();
    php_globals.env.insert("DATABASE_URL", Value::from(url));
    php_globals.putenv(format!("DATABASE_URL={url}").as_bytes());
    Arc::new(Mutex::new(php_globals))
}

/// A test class that extends `KernelTestCase`, with `KERNEL_CLASS` set
/// to `Kernel` (upstream's phpunit.dist.xml). `WiringTest`'s
/// `createKernel()` calls `disableForms()`, but its kernel loads the
/// container cached with forms (see the module's documentation), so
/// every kernel here has forms.
pub struct Hooks {
    class: &'static str,
    globals: Arc<Mutex<Globals>>,
}

impl KernelTestCaseHooks for Hooks {
    fn class(&self) -> &str {
        self.class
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
        (class == KERNEL_CLASS).then(|| kernel(environment, debug, true, Arc::clone(&self.globals)))
    }
}

/// The `KernelTestCase` of the test class `class`.
pub fn kernel_test_case(class: &'static str) -> KernelTestCase<Hooks> {
    let globals = globals();
    KernelTestCase::with_globals(
        Hooks {
            class,
            globals: Arc::clone(&globals),
        },
        globals,
    )
}

/// `new Kernel('test', true)` booted, with `disableForms()` when `forms`
/// is `false` (see the module's documentation: the container is the one
/// with forms either way).
pub fn new_kernel(forms: bool) -> BootedKernel {
    let _ = forms;
    let kernel = kernel("test", true, true, globals()).expect("new Kernel()");
    kernel.boot().expect("boot()");
    kernel
}

/// One booted kernel at a time: the kernels share [`PHP_PROJECT_DIR`]
/// and its cache directory, as PHPUnit runs one test at a time.
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    #[expect(
        clippy::disallowed_methods,
        reason = "a failed test leaves nothing to undo"
    )]
    let guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    guard
}
