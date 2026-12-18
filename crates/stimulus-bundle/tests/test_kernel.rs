//! tests/StimulusIntegrationTestKernel.php: `FrameworkBundle`,
//! `TwigBundle` and `StimulusBundle` with `MicroKernelTrait`, and the
//! autowired `AutowiredStimulusHelperConsumer`, on the classes PHP
//! declared when `data/kernel.json` was recorded (`scripts/record.sh
//! stimulus-kernel`), with the Rust constructors of the classes the
//! kernel's services use.
//!
//! The kernel's cache and log directories are under [`ROOT`] (PHP's are
//! under `sys_get_temp_dir().'/sf_ux_stimulus_tests'`).
//!
//! Upstream: symfony/stimulus-bundle tests/StimulusIntegrationTestKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::{env, fs, process};

use php_value::value::new_object;
use php_value::{Key, PhpArray, PhpObject, Value, php_array};
use serde_json::Value as Json;
use symfony_cache::dependency_injection::register_classes as cache_classes;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, FunctionMetadata, Implementation,
};
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{AbstractKernel, BundleInterface, file_locator};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::{
    env_var_classes, logger_object, recorded_classes, service_locator, services_resetter,
};
use symfony_dotenv::Globals;
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_framework_bundle::{
    FrameworkBundle, cache_warmer as framework_cache_warmer, command, http_services, routing,
    secrets, test,
};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_kernel::kernel::Kernel;
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use symfony_stimulus_bundle::stimulus_bundle::StimulusBundle;
use symfony_stimulus_bundle::dependency_injection::service_objects::{
    STIMULUS_HELPER, stimulus_helper_of,
};
use symfony_twig_bundle::TwigBundle;

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-stimulus-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// `StimulusIntegrationTestKernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\StimulusBundle\\Tests\\StimulusIntegrationTestKernel";

/// `AutowiredStimulusHelperConsumer::class`.
pub const AUTOWIRED_STIMULUS_HELPER_CONSUMER: &str =
    "Symfony\\UX\\StimulusBundle\\Tests\\fixtures\\AutowiredStimulusHelperConsumer";

/// tests/fixtures/AutowiredStimulusHelperConsumer.php: stands in for the
/// form type the documentation tells you to autowire the helper into.
#[derive(Debug)]
pub struct AutowiredStimulusHelperConsumer {
    /// `public StimulusHelper $stimulusHelper`: the `stimulus.helper`
    /// service.
    stimulus_helper: Value,
}

impl AutowiredStimulusHelperConsumer {
    /// `$consumer->stimulusHelper`.
    pub fn stimulus_helper(&self) -> StimulusHelper {
        stimulus_helper_of(&self.stimulus_helper).expect("a StimulusHelper")
    }
}

impl PhpObject for AutowiredStimulusHelperConsumer {
    fn class(&self) -> &str {
        AUTOWIRED_STIMULUS_HELPER_CONSUMER
    }

    fn properties(&self) -> PhpArray {
        php_array!["stimulusHelper" => self.stimulus_helper.clone()]
    }
}

/// `new AutowiredStimulusHelperConsumer($stimulusHelper)`.
fn consumer_classes(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(AUTOWIRED_STIMULUS_HELPER_CONSUMER)
        .map_or_else(
            || ClassMetadata::class(AUTOWIRED_STIMULUS_HELPER_CONSUMER),
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let stimulus_helper = arguments
                .get(&Key::Int(0))
                .or_else(|| arguments.get(&Key::from("stimulusHelper")))
                .cloned()
                .unwrap_or_default();
            // `public StimulusHelper $stimulusHelper`
            assert!(
                stimulus_helper_of(&stimulus_helper).is_some(),
                "{AUTOWIRED_STIMULUS_HELPER_CONSUMER}::__construct(): Argument #1 ($stimulusHelper) must be of type {STIMULUS_HELPER}"
            );
            Ok(Value::Object(new_object(AutowiredStimulusHelperConsumer {
                stimulus_helper,
            })))
        });
    registry.add_class(metadata);
}

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes the bundles create by class, of the classes the kernel's boot
/// creates and of the bundles' services.
pub fn classes() -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    env_var_classes::register_classes(&mut registry);
    service_locator::register_classes(&mut registry);
    event_dispatcher_classes(&mut registry);
    http_client_classes(&mut registry);
    cache_classes(&mut registry);
    symfony_twig_bundle::register_classes(&mut registry);
    symfony_stimulus_bundle::dependency_injection::service_objects::register_classes(
        &mut registry,
    );
    consumer_classes(&mut registry);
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
    command::register_classes(&mut registry);
    file_locator::register_classes(&mut registry);
    config_run_time::register_classes(&mut registry);
    container_bag_object::register_classes(&mut registry);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    registry.add_function(FunctionMetadata {
        name: "current".to_owned(),
        implementation: Some(Implementation::new(current)),
        ..FunctionMetadata::default()
    });
    registry
}

/// PHP's `current($array)`, the factory of the `http_client` service
/// (symfony-rs declares no PHP function `current()`): the first element
/// of the array, `false` for an empty one.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a container factory function returns a Result"
)]
fn current(arguments: &PhpArray) -> Result<Value> {
    Ok(arguments
        .values()
        .next()
        .and_then(Value::as_array)
        .and_then(|array| array.values().next().cloned())
        .unwrap_or(Value::Bool(false)))
}

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, and the packages only the root's require-dev reaches.
pub fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
}

/// `final class StimulusIntegrationTestKernel extends Kernel { use MicroKernelTrait; }`.
pub struct StimulusIntegrationTestKernel {
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for StimulusIntegrationTestKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/project", *ROOT))
    }

    /// `sys_get_temp_dir().'/sf_ux_stimulus_tests/cache'`.
    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/sf_ux_stimulus_tests/cache", *ROOT))
    }

    /// `sys_get_temp_dir().'/sf_ux_stimulus_tests/logs'`.
    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/sf_ux_stimulus_tests/logs", *ROOT)))
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(self.platform())),
            Arc::new(TwigBundle::new()),
            Arc::new(StimulusBundle::new()),
        ])
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        // self::VERSION_ID >= 60100
        container.extension(
            "framework",
            php_array![
                "secret" => "foo",
                "test" => true,
                "http_method_override" => true,
            ],
            false,
        )?;

        container.extension("twig", PhpArray::new(), false)?;

        let _consumer = container
            .services()?
            .set(Some(AUTOWIRED_STIMULUS_HELPER_CONSUMER), None)?
            .autowire(true)?
            .public();
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `new StimulusIntegrationTestKernel()`, after [`install()`]: the
/// "test" environment, with debug.
pub fn integration_kernel() -> Result<Arc<MicroAppKernel<StimulusIntegrationTestKernel>>> {
    install();
    AbstractKernel::with_globals(
        "test",
        true,
        Kernel::wrap(MicroKernel::new(StimulusIntegrationTestKernel {
            classes: Arc::new(classes()),
        })),
        Arc::new(Mutex::new(Globals::new())),
    )
}

/// One kernel at a time: the kernels share their cache directory, as
/// PHPUnit runs one test at a time.
#[expect(
    clippy::disallowed_methods,
    reason = "a test that failed holding the lock leaves nothing to undo"
)]
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}
