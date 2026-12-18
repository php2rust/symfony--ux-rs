//! tests/Kernel/TwigAppKernel.php: `FrameworkBundle`, `TwigBundle`,
//! `StimulusBundle`, `MercureBundle` and `NotifyBundle`, on the classes
//! PHP declared when `data/kernel.json` was recorded
//! (`scripts/record.sh notify-kernel`), with the Rust constructors of the
//! classes the kernel's services use.
//!
//! Upstream: symfony/ux-notify tests/Kernel/TwigAppKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects; Twig extensions are Rc"
)]

use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use std::{env, fs, process};

use mercure_bundle::mercure_bundle::MercureBundle;
use mercure_bundle::service_objects::register_classes as mercure_classes;
use php_value::{PhpArray, Value, php_array};
use serde_json::Value as Json;
use symfony_cache::dependency_injection::register_classes as cache_classes;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_console_dependency_injection::register_classes as console_classes;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, FunctionMetadata, Implementation,
};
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
use symfony_event_dispatcher::dependency_injection::{
    CallableObject, register_classes as event_dispatcher_classes,
};
use symfony_finder::fs::realpath;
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
use symfony_stimulus_bundle::dependency_injection::service_objects::register_classes as stimulus_classes;
use symfony_stimulus_bundle::stimulus_bundle::StimulusBundle;
use symfony_twig_bridge::service::ExtensionObject;
use symfony_twig_bundle::{TwigBundle, register_classes as twig_bundle_classes};
use symfony_ux_notify::notify_bundle::NotifyBundle;
use symfony_ux_notify::register_classes as notify_classes;
use symfony_web_link::event_listener::add_link_header_listener::{
    AddLinkHeaderListener, CLASS as ADD_LINK_HEADER_LISTENER,
};
use twig::extension::Extension;

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-notify-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's
/// checkout, the directory of its `composer.json`), which the recording
/// writes as `ROOT/project`. The kernel here has the same one: the cache
/// pools' namespaces hash it (`cache.prefix.seed`).
pub const PHP_PROJECT_DIR: &str = "/work/upstream/symfony/ux-notify";

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes and of the bundles' services; for [`Use::Boot`], also those of
/// the classes the kernel's boot creates.
pub fn classes(r#use: Use) -> ClassRegistry {
    let recorded = recorded_classes::registry(&DATA["classes"], &ROOT);
    let mut registry = recorded.clone();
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
    mercure_classes(target);
    notify_classes(target);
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
    // The recorded static method values (getSubscribedEvents()) the
    // registrations above replaced.
    registry.adopt_implementations(&recorded);
    web_link(&mut registry);
    registry.add_function(FunctionMetadata {
        name: "current".to_owned(),
        implementation: Some(Implementation::new(current)),
        ..FunctionMetadata::default()
    });
    registry
}

/// PHP's `current($array)`, the factory of `http_client.uri_template.inner`
/// (symfony-rs declares no PHP function `current()`): the first element of
/// the array, `false` for an empty one.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a container factory function returns a Result"
)]
fn current(arguments: &PhpArray) -> symfony_dependency_injection::Result<Value> {
    Ok(arguments
        .values()
        .next()
        .and_then(Value::as_array)
        .and_then(|array| array.values().next().cloned())
        .unwrap_or(Value::Bool(false)))
}

/// `Symfony\Bridge\Twig\Extension\WebLinkExtension`.
const WEB_LINK_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\WebLinkExtension";

/// twig-bridge's `WebLinkExtension` (`TwigBundle` adds it when
/// symfony/web-link, a requirement of symfony/mercure-bundle, is
/// installed), which symfony-rs does not port: a stand-in without its
/// `link()`, `preload()`... functions, which no template of the tests
/// calls.
#[derive(Debug)]
struct WebLinkExtensionStandIn;

impl Extension for WebLinkExtensionStandIn {
    fn name(&self) -> &'static str {
        WEB_LINK_EXTENSION
    }
}

/// The constructors of web-link's services: `new AddLinkHeaderListener()`
/// (symfony-rs ports the listener but does not register its
/// constructor) and `new WebLinkExtension($requestStack)` (the stand-in).
fn web_link(registry: &mut ClassRegistry) {
    let listener = registry
        .class(ADD_LINK_HEADER_LISTENER)
        .map_or_else(
            || ClassMetadata::class(ADD_LINK_HEADER_LISTENER),
            |c| (*c).clone(),
        )
        .with_constructor(|_| {
            Ok(CallableObject::subscriber(Arc::new(AddLinkHeaderListener::default())).into_value())
        });
    registry.add_class(listener);
    let extension = registry
        .class(WEB_LINK_EXTENSION)
        .map_or_else(
            || ClassMetadata::class(WEB_LINK_EXTENSION),
            |c| (*c).clone(),
        )
        .with_constructor(|_| {
            Ok(ExtensionObject::value(WEB_LINK_EXTENSION, || {
                let extension: Rc<dyn Extension> = Rc::new(WebLinkExtensionStandIn);
                Ok(extension)
            }))
        });
    registry.add_class(extension);
}

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, and the packages only the root's require-dev reaches.
pub fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
}

/// `TwigAppKernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\Notify\\Tests\\Kernel\\TwigAppKernel";

/// What the kernel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// To boot, as upstream's tests do: `createTmpDir()` gives a new
    /// directory per call
    /// (`sys_get_temp_dir().'/notify_bundle/'.uniqid($type.'_', true)`).
    Boot,
    /// To compare its compiled container with PHP's: on the recorded
    /// classes only, in `ROOT/cache` and `ROOT/logs`.
    Compile,
}

/// `class TwigAppKernel extends Kernel`.
pub struct TwigAppKernel {
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    r#use: Use,
    mercure_hub: String,
}

impl TwigAppKernel {
    /// The kernel's subclass, on [`classes()`], with the `notify`
    /// bundle's `mercure_hub`.
    pub fn new(r#use: Use, mercure_hub: &str) -> Self {
        Self {
            mercure_hub: mercure_hub.to_owned(),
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
                "{}/notify_bundle/{type}_{}",
                *ROOT,
                UNIQUE.fetch_add(1, Ordering::SeqCst)
            ),
        };
        fs::create_dir_all(&dir).expect("tmp dir");
        dir
    }
}

impl KernelSubclass for TwigAppKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(Platform::default())),
            Arc::new(TwigBundle::new()),
            Arc::new(StimulusBundle::new()),
            Arc::new(MercureBundle::new()),
            // The root package of upstream's install.
            Arc::new(NotifyBundle::at(PHP_PROJECT_DIR)),
        ])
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
        configure(&mut container, &self.mercure_hub)
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// The closure of `registerContainerConfiguration()`.
fn configure(container: &mut ContainerBuilder, mercure_hub: &str) -> Result<()> {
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
    let jwt = php_array![
        "secret" => "$ecret",
        "publish" => "*",
    ];
    let mut default = php_array![
        "url" => "http://localhost:9090/.well-known/mercure",
        "public_url" => "http://localhost:9090/.well-known/mercure",
        "jwt" => jwt.clone(),
    ];
    let mut hubs = php_array![];

    // MercureBundle 0.6 defaults "protocol_version" to "1.0", and its "jwt.secret" hubs then require the RFC 9068 claims.
    if supports_protocol_version() {
        default.insert("protocol_version", Value::from("0.x"));
        let mut v1_jwt = jwt;
        v1_jwt.insert(
            "claims",
            Value::Array(php_array![
                "iss" => "https://example.com",
                "sub" => "test",
                "client_id" => "test",
            ]),
        );
        hubs.insert("default", Value::Array(default));
        hubs.insert(
            "v1",
            Value::Array(php_array![
                "url" => "http://localhost:9090/.well-known/mercure",
                "protocol_version" => "1.0",
                "jwt" => v1_jwt,
            ]),
        );
    } else {
        hubs.insert("default", Value::Array(default));
    }

    container.load_from_extension("mercure", Some(php_array!["hubs" => hubs]))?;
    container.load_from_extension("notify", Some(php_array!["mercure_hub" => mercure_hub]))?;

    container
        .set_alias("test.notify.twig_runtime", "notify.twig_runtime")?
        .set_public(true);
    Ok(())
}

/// `supportsProtocolVersion()`: whether the installed
/// symfony/mercure-bundle satisfies `>=0.5` (`InstalledVersions` of the
/// recorded install, set here: a test can call this before any kernel
/// is made).
pub fn supports_protocol_version() -> bool {
    install();
    let version = composer::get_version("symfony/mercure-bundle")
        .ok()
        .flatten()
        .unwrap_or_default();
    let mut parts = version
        .trim_start_matches('v')
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0));
    let major = parts.next().unwrap_or(0);
    let minor = parts.next().unwrap_or(0);
    (major, minor) >= (0, 5)
}

/// `new TwigAppKernel('test', true, $mercureHub)`, after [`install()`].
pub fn kernel(r#use: Use, mercure_hub: &str) -> Arc<AppKernel<TwigAppKernel>> {
    install();
    Kernel::create("test", true, TwigAppKernel::new(r#use, mercure_hub)).unwrap()
}
