//! tests/Kernel: `EmptyAppKernel` (`CropperjsBundle`),
//! `FrameworkAppKernel` (and `FrameworkBundle`) and `TwigAppKernel` (and
//! `TwigBundle`), with `AppKernelTrait`'s cache and log directories, on
//! the classes PHP declared when `data/kernel.json` was recorded
//! (`scripts/record.sh cropperjs-kernel`), with the Rust constructors of
//! the classes the kernels' services use.
//!
//! Upstream: symfony/ux-cropperjs tests/Kernel/TwigAppKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects; twig shares extensions (Rc)"
)]

use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Once};
use std::{env, fs, process};

use php_value::{PhpArray, php_array};
use serde_json::Value as Json;
use symfony_cache::dependency_injection::register_classes as cache_classes;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_console_dependency_injection::register_classes as console_classes;
use symfony_dependency_injection::alias::Alias;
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
use symfony_finder::embedded;
use symfony_finder::fs::realpath;
use symfony_form::dependency_injection::register_classes as form_classes;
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
use symfony_property_access::dependency_injection::register_classes as property_access_classes;
use symfony_property_info::dependency_injection::register_classes as property_info_classes;
use symfony_twig_bridge::service::{ExtensionObject, register_templates};
use symfony_twig_bundle::{TwigBundle, register_classes as twig_bundle_classes};
use symfony_ux_cropperjs::cropperjs_bundle::{CropperjsBundle, DIR};
use symfony_ux_cropperjs::register_classes as cropperjs_classes;
use symfony_validator::dependency_injection::register_classes as validator_classes;
use twig::extension::Extension;

use crate::generated::fixtures;

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-cropperjs-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's
/// checkout, the directory of its `composer.json`), which the recording
/// writes as `ROOT/project`. The kernel here has the same one: the cache
/// pools' namespaces hash it (`cache.prefix.seed`).
pub const PHP_PROJECT_DIR: &str = "/work/upstream/symfony/ux-cropperjs";

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes and of the bundles' services; for [`Use::Boot`], also those of
/// the classes the kernel's boot creates.
pub fn classes(r#use: Use) -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    // The validation configuration (both kernels).
    validator_files();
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
    cropperjs_classes(target);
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
    // The form services (PHP declares the ones a form needs when it
    // builds and renders the form).
    form_classes(&mut registry);
    // The validator services (the `validation` configuration).
    validator_classes(&mut registry);
    property_info_classes(&mut registry);
    property_access_classes(&mut registry);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    form_extension_file(&mut registry);
    expression_extension(&mut registry);
    registry
}

/// `Symfony\Bridge\Twig\Extension\ExpressionExtension`.
const EXPRESSION_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\ExpressionExtension";

/// twig-bridge's `ExpressionExtension` (`TwigBundle` adds it when
/// symfony/expression-language is installed), which symfony-rs does not
/// construct: a stand-in without its `expression()` function, which no
/// template of the tests calls.
#[derive(Debug)]
struct ExpressionExtensionStandIn;

impl Extension for ExpressionExtensionStandIn {
    fn name(&self) -> &'static str {
        EXPRESSION_EXTENSION
    }
}

/// `new ExpressionExtension()`: the stand-in.
fn expression_extension(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(EXPRESSION_EXTENSION)
        .map_or_else(
            || ClassMetadata::class(EXPRESSION_EXTENSION),
            |c| (*c).clone(),
        )
        .with_constructor(|_| {
            Ok(ExtensionObject::value(EXPRESSION_EXTENSION, || {
                let extension: Rc<dyn Extension> = Rc::new(ExpressionExtensionStandIn);
                Ok(extension)
            }))
        });
    registry.add_class(metadata);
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

/// The test kernel's templates (`tests/Kernel/templates`), where its
/// `default_path` (`__DIR__.'/templates'`) is: under the package's
/// embedded directory, with the compiled templates (`build.rs`) for the
/// Twig loader.
const TEMPLATES: &[(&str, &[u8])] = &[(
    "cropper_form.html.twig",
    include_bytes!("Kernel/templates/cropper_form.html.twig"),
)];

/// `__DIR__.'/templates'` of the test kernel.
pub fn default_path() -> String {
    format!("vendor://{DIR}/tests/Kernel/templates")
}

fn templates() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for (file, contents) in TEMPLATES {
            embedded::embed(&format!("{DIR}/tests/Kernel/templates/{file}"), contents);
        }
        register_templates("ux-cropperjs kernel", || fixtures::TEMPLATES);
    });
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
    /// `TwigAppKernel`.
    Twig,
}

impl Which {
    /// The kernel's short class name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "EmptyAppKernel",
            Self::Framework => "FrameworkAppKernel",
            Self::Twig => "TwigAppKernel",
        }
    }

    /// The kernel's class.
    const fn class(self) -> &'static str {
        match self {
            Self::Empty => "Symfony\\UX\\Cropperjs\\Tests\\Kernel\\EmptyAppKernel",
            Self::Framework => "Symfony\\UX\\Cropperjs\\Tests\\Kernel\\FrameworkAppKernel",
            Self::Twig => "Symfony\\UX\\Cropperjs\\Tests\\Kernel\\TwigAppKernel",
        }
    }
}

/// What the kernel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// To boot, as upstream's tests do: `createTmpDir()` gives a new
    /// directory per call
    /// (`sys_get_temp_dir().'/cropperjs_bundle/'.uniqid($type.'_', true)`).
    Boot,
    /// To compare its compiled container with PHP's: on the recorded
    /// classes only, in `ROOT/cache` and `ROOT/logs`.
    Compile,
}

/// `class TwigAppKernel extends Kernel` and the other test kernels.
pub struct AppKernelSubclass {
    which: Which,
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    r#use: Use,
}

impl AppKernelSubclass {
    /// The kernel's subclass, on [`classes()`].
    pub fn new(which: Which, r#use: Use) -> Self {
        Self {
            which,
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
                "{}/cropperjs_bundle/{type}_{}",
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
        self.which.class()
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(match self.which {
            Which::Empty => vec![Arc::new(CropperjsBundle::new())],
            Which::Framework => vec![
                Arc::new(FrameworkBundle::new(Platform::default())),
                Arc::new(CropperjsBundle::new()),
            ],
            Which::Twig => vec![
                Arc::new(FrameworkBundle::new(Platform::default())),
                Arc::new(TwigBundle::new()),
                Arc::new(CropperjsBundle::new()),
            ],
        })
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
        match self.which {
            // registerContainerConfiguration() does nothing.
            Which::Empty => Ok(()),
            Which::Framework => configure_framework(&mut container),
            Which::Twig => configure_twig(&mut container),
        }
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// The `framework` configuration of both kernels' closures.
fn framework_config() -> PhpArray {
    php_array![
        "secret" => "$ecret",
        "test" => true,
        "http_method_override" => false,
        "php_errors" => php_array!["log" => true],
        "validation" => php_array![
            "email_validation_mode" => "html5",
        ],
        // self::VERSION_ID >= 60200
        "handle_all_throwables" => true,
    ]
}

/// The closure of `FrameworkAppKernel::registerContainerConfiguration()`.
fn configure_framework(container: &mut ContainerBuilder) -> Result<()> {
    container.load_from_extension("framework", Some(framework_config()))?;
    Ok(())
}

/// The closure of `TwigAppKernel::registerContainerConfiguration()`.
fn configure_twig(container: &mut ContainerBuilder) -> Result<()> {
    container.load_from_extension("framework", Some(framework_config()))?;
    container.load_from_extension(
        "twig",
        Some(php_array![
            "default_path" => default_path(),
            "strict_variables" => true,
        ]),
    )?;

    // create a public alias - FormFactoryInterface is removed otherwise
    container.set_alias(
        "public_form_factory",
        Alias::new(FORM_FACTORY_INTERFACE, true),
    )?;
    Ok(())
}

/// `FormFactoryInterface::class`.
const FORM_FACTORY_INTERFACE: &str = "Symfony\\Component\\Form\\FormFactoryInterface";

/// `new <Which>AppKernel('test', true)`, after [`install()`].
pub fn kernel(which: Which, r#use: Use) -> Arc<AppKernel<AppKernelSubclass>> {
    install();
    templates();
    Kernel::create("test", true, AppKernelSubclass::new(which, r#use)).unwrap()
}
