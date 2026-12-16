//! tests/Kernel: `FrameworkAppKernel` (`FrameworkBundle`,
//! `StimulusBundle` and `UXMapBundle`), `TwigAppKernel` (and
//! `TwigBundle`) and `TwigComponentKernel` (and `TwigComponentBundle`),
//! with `AppKernelTrait`'s cache and log directories, on the classes PHP
//! declared when `data/kernel.json` was recorded
//! (`scripts/record.sh map-kernel`), with the Rust constructors of the
//! classes the kernels' services use.
//!
//! Upstream: symfony/ux-map tests/Kernel/AppKernelTrait.php tests/Kernel/FrameworkAppKernel.php tests/Kernel/TwigAppKernel.php tests/Kernel/TwigComponentKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Once};
use std::{env, fs, process};

use php_value::{PhpArray, Thrown, Value, php_array};
use serde_json::Value as Json;
use symfony_cache::dependency_injection::register_classes as cache_classes;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_console_dependency_injection::register_classes as console_classes;
use symfony_dependency_injection::alias::Alias;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::Result as DiResult;
use symfony_dependency_injection::kernel::{
    BundleClasses, BundleInterface, KernelInterface as _, SERVICES_BUNDLE, ServicesBundle,
    file_locator,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::{
    env_var_classes, logger_object, recorded_classes, service_locator, services_resetter,
};
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::test::TestContainer;
use symfony_framework_bundle::{
    FrameworkBundle, cache_warmer as framework_cache_warmer, command, http_services, routing,
    secrets, test,
};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_property_access::dependency_injection as property_access_dependency_injection;
use symfony_property_info::dependency_injection::register_classes as property_info_classes;
use symfony_stimulus_bundle::dependency_injection::service_objects::register_classes as stimulus_classes;
use symfony_stimulus_bundle::stimulus_bundle::StimulusBundle;
use symfony_twig_bridge::service::register_templates;
use symfony_twig_bundle::{TwigBundle, register_classes as twig_bundle_classes};
use symfony_ux_map::register_classes as map_classes;
use symfony_ux_map::ux_map_bundle::UxMapBundle;
use symfony_ux_twig_component::twig_component_bundle::TwigComponentBundle;

use crate::generated;

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-map-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's
/// checkout, the directory of its `composer.json`), which the recording
/// writes as `ROOT/project`. The kernel here has the same one: the cache
/// pools' namespaces hash it (`cache.prefix.seed`).
pub const PHP_PROJECT_DIR: &str = "/work/upstream/symfony/ux-map";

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
    symfony_ux_twig_component::register_classes(target);
    map_classes(target);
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
    // The services of the components (`TwigComponentKernel`).
    property_access_dependency_injection::register_classes(&mut registry);
    property_info_classes(&mut registry);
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
    /// `FrameworkAppKernel`.
    Framework,
    /// `TwigAppKernel`.
    Twig,
    /// `TwigComponentKernel`.
    TwigComponent,
}

impl Which {
    /// The kernel's short class name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Framework => "FrameworkAppKernel",
            Self::Twig => "TwigAppKernel",
            Self::TwigComponent => "TwigComponentKernel",
        }
    }

    /// The kernel's class.
    const fn class(self) -> &'static str {
        match self {
            Self::Framework => "Symfony\\UX\\Map\\Tests\\Kernel\\FrameworkAppKernel",
            Self::Twig => "Symfony\\UX\\Map\\Tests\\Kernel\\TwigAppKernel",
            Self::TwigComponent => "Symfony\\UX\\Map\\Tests\\Kernel\\TwigComponentKernel",
        }
    }
}

/// What the kernel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// To boot, as upstream's tests do: `createTmpDir()` gives a new
    /// directory per call
    /// (`sys_get_temp_dir().'/map_bundle/'.uniqid($type.'_', true)`).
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
                "{}/map_bundle/{type}_{}",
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

    fn register_bundles(
        &self,
        _kernel: &AppKernel<Self>,
    ) -> DiResult<Vec<Arc<dyn BundleInterface>>> {
        let mut bundles: Vec<Arc<dyn BundleInterface>> = vec![
            Arc::new(FrameworkBundle::new(Platform::default())),
            Arc::new(StimulusBundle::new()),
        ];
        if self.which != Which::Framework {
            bundles.push(Arc::new(TwigBundle::new()));
        }
        if self.which == Which::TwigComponent {
            bundles.push(Arc::new(TwigComponentBundle::new()));
        }
        bundles.push(Arc::new(UxMapBundle::bundle()));
        Ok(bundles)
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> DiResult<String> {
        Ok(PHP_PROJECT_DIR.to_owned())
    }

    fn get_cache_dir(&self, _kernel: &AppKernel<Self>) -> DiResult<String> {
        Ok(self.create_tmp_dir("cache"))
    }

    fn get_log_dir(&self, _kernel: &AppKernel<Self>) -> DiResult<Option<String>> {
        Ok(Some(self.create_tmp_dir("logs")))
    }

    /// `$loader->load(static function (ContainerBuilder $container) {
    /// ... })`: the closure, run on the container.
    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> DiResult<()> {
        let mut container = container.lock().expect("the container is not poisoned");
        configure(self.which, &mut container)
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// The closure of `registerContainerConfiguration()` of the kernel
/// `which`.
fn configure(which: Which, container: &mut ContainerBuilder) -> DiResult<()> {
    let framework = match which {
        Which::Framework => php_array![
            "secret" => "$ecret",
            "test" => true,
            "http_method_override" => false,
            // self::VERSION_ID >= 70300
            "property_info" => php_array!["with_constructor_extractor" => false],
        ],
        Which::Twig => php_array![
            "secret" => "$ecret",
            "test" => true,
            "http_method_override" => false,
            "php_errors" => php_array!["log" => true],
            // self::VERSION_ID >= 60200
            "handle_all_throwables" => true,
        ],
        Which::TwigComponent => php_array![
            "secret" => "$ecret",
            "test" => true,
            "http_method_override" => false,
        ],
    };
    container.load_from_extension("framework", Some(framework))?;
    if which != Which::Framework {
        container.load_from_extension(
            "twig",
            Some(php_array![
                "default_path" => format!("{PHP_PROJECT_DIR}/tests/Kernel/templates"),
                "strict_variables" => true,
            ]),
        )?;
    }
    if which == Which::TwigComponent {
        container.load_from_extension(
            "twig_component",
            Some(php_array![
                "defaults" => PhpArray::new(),
                "anonymous_template_directory" => "components",
            ]),
        )?;
    }
    container.load_from_extension("ux_map", Some(PhpArray::new()))?;

    container.set_alias(
        "test.ux_map.renderers",
        Alias::new("ux_map.renderers", true),
    )?;
    Ok(())
}

/// The strings the tests give `createTemplate()`, compiled by the build
/// script, for the Twig loader.
fn templates() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| register_templates("ux-map kernel", || generated::TEMPLATES));
}

/// `new <Which>('test', true)`, after [`install()`].
pub fn kernel(which: Which, r#use: Use) -> Arc<AppKernel<AppKernelSubclass>> {
    install();
    templates();
    Kernel::create("test", true, AppKernelSubclass::new(which, r#use)).unwrap()
}

/// A booted kernel `which` (`self::bootKernel()`), with its test
/// container (`self::getContainer()`).
pub struct Booted {
    /// The kernel, booted while the test runs.
    _kernel: Arc<AppKernel<AppKernelSubclass>>,
    container: Value,
}

impl Booted {
    /// `self::bootKernel()` of a `KernelTestCase` on the kernel `which`.
    pub fn new(which: Which) -> Self {
        let kernel = kernel(which, Use::Boot);
        kernel.boot().unwrap();
        let container = kernel
            .get_container()
            .unwrap()
            .get("test.service_container", InvalidBehavior::Exception)
            .unwrap()
            .unwrap_or_default();
        Self {
            _kernel: kernel,
            container,
        }
    }

    /// `self::getContainer()`.
    pub fn container(&self) -> &TestContainer {
        TestContainer::from_value(&self.container).expect("test container")
    }

    /// `self::getContainer()->get($id)`.
    pub fn get(&self, id: &str) -> Value {
        self.container()
            .get(id, InvalidBehavior::Exception)
            .unwrap()
            .expect(id)
    }

    /// `self::getContainer()->set($id, $service)`.
    pub fn set(&self, id: &str, service: Value) {
        self.container().set(id, service).unwrap();
    }
}

/// `$object->$method(...$arguments)`.
///
/// # Panics
///
/// When `object` is not an object or has no method `method`.
pub fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let Value::Object(object) = object else {
        panic!("{method}() on {}", object.debug_type());
    };
    object.call_method(method, arguments).expect("method")
}
