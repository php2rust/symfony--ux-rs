//! tests/Kernel/TwigAppKernel.php: `FrameworkBundle`, `TwigBundle`,
//! `StimulusBundle` and `ChartjsBundle`, on the classes PHP declared when
//! `data/kernel.json` was recorded (`scripts/record.sh chartjs-kernel`),
//! with the Rust constructors of the classes the kernel's services use.
//!
//! Upstream's kernel makes new cache and log directories under
//! `sys_get_temp_dir().'/chartjs_bundle/'` on each call; the recording
//! writes them as `ROOT/chartjs_bundle/cache` and `.../logs`, which are
//! the kernel's directories here.
//!
//! Upstream: symfony/ux-chartjs tests/Kernel/TwigAppKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), and twig its extensions (Rc), as PHP shares objects"
)]

use std::rc::Rc;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::{env, fs, process};

use php_value::php_array;
use serde_json::Value as Json;
use symfony_cache::dependency_injection as cache_dependency_injection;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, SERVICES_BUNDLE, ServicesBundle, file_locator,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::{
    Alias, ContainerBuilder, env_var_classes, logger_object, recorded_classes, service_locator,
};
use symfony_dotenv::Globals;
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::resources::config::php_files as framework_php_files;
use symfony_framework_bundle::test::TestKernel as BootedKernel;
use symfony_framework_bundle::{
    FrameworkBundle, cache_warmer as framework_cache_warmer, command, http_services, routing,
    secrets, test,
};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_stimulus_bundle::dependency_injection::service_objects as stimulus_service_objects;
use symfony_stimulus_bundle::stimulus_bundle::StimulusBundle;
use symfony_twig_bridge::service::ExtensionObject;
use symfony_twig_bundle::TwigBundle;
use symfony_ux_chartjs::chartjs_bundle::ChartjsBundle;
use twig::extension::Extension;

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

/// The kernel's project directory when PHP ran it (the package's copy),
/// which the recording writes as `ROOT/project`. The kernel here has the
/// same one: the cache pools' namespaces hash it (`cache.prefix.seed`).
pub const PHP_PROJECT_DIR: &str = "/tmp/ux-chartjs";

/// `TwigAppKernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\Chartjs\\Tests\\Kernel\\TwigAppKernel";

/// `AbstractVault::class`, `SodiumVault`'s parent.
const ABSTRACT_VAULT: &str = "Symfony\\Bundle\\FrameworkBundle\\Secrets\\AbstractVault";

/// `SodiumVault::class`, which the booted container creates.
const SODIUM_VAULT: &str = "Symfony\\Bundle\\FrameworkBundle\\Secrets\\SodiumVault";

/// The classes PHP declared, with the Rust constructors of the classes
/// the kernel's boot creates and of the bundles' services.
pub fn classes() -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    event_dispatcher_classes(&mut registry);
    env_var_classes::register_classes(&mut registry);
    service_locator::register_classes(&mut registry);
    http_client_classes(&mut registry);
    symfony_twig_bundle::register_classes(&mut registry);
    kernel_cache_warmer::register_classes(&mut registry);
    cache_clearer::register_classes(&mut registry);
    debug_handlers_listener::register_classes(&mut registry);
    log::register_classes(&mut registry);
    framework_cache_warmer::register_classes(&mut registry);
    test::register_classes(&mut registry);
    // The vault, and `LazyString` only when PHP declared it: symfony/string
    // is not installed, so FrameworkBundle keeps no `secrets.decryption_key`.
    let mut vault = ClassRegistry::new();
    secrets::register_classes(&mut vault);
    for class in [ABSTRACT_VAULT, SODIUM_VAULT] {
        if let Some(class) = vault.class(class) {
            registry.add_implementation((*class).clone());
        }
    }
    cache_dependency_injection::register_classes(&mut registry);
    logger_object::register_classes(&mut registry);
    routing::register_classes(&mut registry);
    http_services::register_classes(&mut registry);
    command::register_classes(&mut registry);
    file_locator::register_classes(&mut registry);
    config_run_time::register_classes(&mut registry);
    container_bag_object::register_classes(&mut registry);
    stimulus_service_objects::register_classes(&mut registry);
    symfony_ux_chartjs::register_classes(&mut registry);
    import_map_extension(&mut registry);
    registry
}

/// twig-bridge's `ImportMapExtension::class`.
const IMPORT_MAP_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\ImportMapExtension";

/// twig-bridge's `ImportMapExtension`, which symfony-rs has not ported:
/// an extension without callables, as no test renders `importmap()`.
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

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, and the packages only the root's require-dev reaches.
pub fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
    // FrameworkBundle's service files are on disk in PHP's install, where
    // the `AssetMapper` checks of ChartjsExtension::prepend() and
    // StimulusExtension::prepend() find `Resources/config/asset_mapper.php`;
    // the port embeds them when the extension loads them.
    drop(framework_php_files());
}

/// `class TwigAppKernel extends Kernel`.
pub struct TwigAppKernel {
    pub classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
}

impl TwigAppKernel {
    /// The kernel, on [`classes()`].
    pub fn new() -> Self {
        Self {
            classes: Arc::new(classes()),
            // FrameworkBundle requires ServicesBundle (#[RequiredBundle]).
            bundle_classes: BundleClasses::new()
                .with(SERVICES_BUNDLE, Vec::new(), || {
                    Arc::new(ServicesBundle::bundle())
                })
                .with(
                    FrameworkBundle::CLASS,
                    FrameworkBundle::required_bundles(),
                    || Arc::new(FrameworkBundle::new(Platform::default())),
                ),
        }
    }
}

impl KernelSubclass for TwigAppKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(PHP_PROJECT_DIR.to_owned())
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

    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        let mut container = lock(container);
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

        container.set_alias("test.chartjs.builder", Alias::new("chartjs.builder", true))?;
        container.set_alias(
            "test.chartjs.twig_extension",
            Alias::new("chartjs.twig_extension", true),
        )?;
        drop(container);
        Ok(())
    }

    /// `getCacheDir()`: `createTmpDir('cache')`.
    fn get_cache_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(tmp_dir("cache"))
    }

    /// `getLogDir()`: `createTmpDir('logs')`.
    fn get_log_dir(&self, _kernel: &AppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(tmp_dir("logs")))
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// The container; a panic that poisoned its lock left it as it was.
#[expect(
    clippy::disallowed_methods,
    reason = "the kernel's own container, which the test only reads afterwards"
)]
fn lock(container: &SharedContainer) -> MutexGuard<'_, ContainerBuilder> {
    container.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `createTmpDir($type)`, at the path the recording writes.
fn tmp_dir(r#type: &str) -> String {
    let dir = format!("{}/chartjs_bundle/{type}", *ROOT);
    fs::create_dir_all(&dir).expect("tmp dir");
    dir
}

/// `new TwigAppKernel($environment, $debug)`, after [`install()`].
pub fn kernel(environment: &str, debug: bool) -> Result<Arc<AppKernel<TwigAppKernel>>> {
    install();
    AbstractKernel::with_globals(
        environment,
        debug,
        Kernel::wrap(TwigAppKernel::new()),
        Arc::new(Mutex::new(Globals::new())),
    )
}

/// The kernel as `KernelInterface`.
pub fn booted_kernel(environment: &str, debug: bool) -> Result<BootedKernel> {
    Ok(kernel(environment, debug)?)
}

/// One booted kernel at a time: the kernels share their cache directory,
/// as PHPUnit runs one test at a time.
#[expect(
    clippy::disallowed_methods,
    reason = "a test that failed holding the lock leaves nothing to undo"
)]
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    // a test that failed holding the lock leaves nothing to undo
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}
