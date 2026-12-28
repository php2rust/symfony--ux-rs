//! tests/Kernel/FrameworkAppKernel.php: `FrameworkBundle`, `TwigBundle`,
//! `MercureBundle`, `StimulusBundle` and `TurboBundle` with
//! `MicroKernelTrait`, on the classes PHP declared when
//! `data/kernel.json` was recorded (`scripts/record.sh turbo-kernel`),
//! with the Rust constructors of the classes the kernel's services use.
//! [`kernel_test_case()`] is a `KernelTestCase` (`KERNEL_CLASS` is
//! upstream's `FrameworkAppKernel`).
//!
//! The kernel's controllers (`turboRequest()` and `turboFrameRequest()`)
//! are the http-kernel program of the thread ([`declare_program()`]).
//! The cache and log directories are `ROOT/cache/<environment>` and
//! `ROOT/logs` (upstream: `sys_get_temp_dir().'/ux_turbo/...'`), and one
//! kernel runs at a time ([`one_at_a_time()`]).
//!
//! Upstream: symfony/ux-turbo tests/Kernel/FrameworkAppKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects; Twig extensions are Rc"
)]

use std::error::Error as StdError;
use std::rc::Rc;
use std::result::Result as StdResult;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Once, PoisonError};
use std::{env, fs, process};

use mercure_bundle::mercure_bundle::MercureBundle;
use mercure_bundle::service_objects::register_classes as mercure_classes;
use php_value::constants::Registry;
use php_value::{Handle, PhpArray, Value, php_array};
use serde_json::Value as Json;
use symfony_cache::dependency_injection::register_classes as cache_classes;
use symfony_config::loader::LoaderInterface;
use symfony_config::{Error as ConfigError, composer};
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, FunctionMetadata, Implementation,
};
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleInterface, KernelInterface as _, file_locator,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::{
    env_var_classes, logger_object, recorded_classes, service_locator, services_resetter,
};
use symfony_dotenv::Globals;
use symfony_event_dispatcher::dependency_injection::{
    CallableObject, register_classes as event_dispatcher_classes,
};
use symfony_finder::fs::realpath;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_framework_bundle::test::{
    KernelTestCase, KernelTestCaseHooks, TestKernel as BootedKernel,
};
use symfony_framework_bundle::{
    FrameworkBundle, clock_services, command, http_services, request_services, secrets,
    string_services, test,
};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry as HttpClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::kernel::Kernel;
use symfony_http_kernel::program::{self, Program};
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_property_access::dependency_injection::register_classes as property_access_classes;
use symfony_routing::loader::configurator::RoutingConfigurator;
use symfony_routing::loader::configurator::traits::{AddTrait as _, RouteTrait as _};
use symfony_stimulus_bundle::dependency_injection::service_objects::register_classes as stimulus_classes;
use symfony_stimulus_bundle::stimulus_bundle::StimulusBundle;
use symfony_twig_bridge::service::{ExtensionObject, register_templates};
use symfony_twig_bundle::{TwigBundle, register_classes as twig_bundle_classes};
use symfony_ux_turbo::service_objects::{register_classes as turbo_classes, turbo_frame_of};
use symfony_ux_turbo::turbo_bundle::TurboBundle;
use symfony_ux_turbo::turbo_frame::TurboFrame;
use symfony_ux_twig_component::twig_component_bundle::TwigComponentBundle;
use symfony_web_link::event_listener::add_link_header_listener::{
    AddLinkHeaderListener, CLASS as ADD_LINK_HEADER_LISTENER,
};
use twig::extension::Extension;

use crate::generated::kernel as compiled;

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-turbo-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's
/// checkout, the directory of its `composer.json`), which the recording
/// writes as `ROOT/project`. The kernel here has the same one: the
/// cache pools' namespaces hash it (`cache.prefix.seed`), and the
/// kernel writes nothing there.
pub const PHP_PROJECT_DIR: &str = "/work/upstream/symfony/ux-turbo";

/// `FrameworkAppKernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\Turbo\\Tests\\Kernel\\FrameworkAppKernel";

/// `Request::class`.
const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";

/// The classes PHP declared, the package's files where PHP had them
/// ([`PHP_PROJECT_DIR`]), with the Rust constructors of the compiler
/// passes, of the bundles' services and of the classes the kernel's
/// boot creates.
pub fn classes() -> ClassRegistry {
    let recorded = recorded_classes::registry(&DATA["classes"], &ROOT);
    let mut registry = recorded.clone();
    env_var_classes::register_classes(&mut registry);
    service_locator::register_classes(&mut registry);
    event_dispatcher_classes(&mut registry);
    cache_classes(&mut registry);
    http_client_classes(&mut registry);
    property_access_classes(&mut registry);
    twig_bundle_classes(&mut registry);
    mercure_classes(&mut registry);
    stimulus_classes(&mut registry);
    symfony_ux_twig_component::register_classes(&mut registry);
    turbo_classes(&mut registry);
    string_services::register_classes(&mut registry);
    kernel_cache_warmer::register_classes(&mut registry);
    cache_clearer::register_classes(&mut registry);
    debug_handlers_listener::register_classes(&mut registry);
    log::register_classes(&mut registry);
    logger_object::register_classes(&mut registry);
    services_resetter::register_classes(&mut registry);
    test::register_classes(&mut registry);
    secrets::register_classes(&mut registry);
    http_services::register_classes(&mut registry);
    request_services::register_classes(&mut registry);
    command::register_classes(&mut registry);
    clock_services::register_classes(&mut registry);
    file_locator::register_classes(&mut registry);
    config_run_time::register_classes(&mut registry);
    container_bag_object::register_classes(&mut registry);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    // The recorded static method values (getSubscribedEvents()) the
    // registrations above replaced.
    registry.adopt_implementations(&recorded);
    expression_extension(&mut registry);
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

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, and the packages only the root's require-dev reaches; and
/// the compiled templates of the tests.
pub fn install() {
    static TEMPLATES: Once = Once::new();
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
    TEMPLATES.call_once(|| {
        register_templates("ux-turbo kernel", || compiled::TEMPLATES);
    });
}

/// A thrown error of a controller.
fn thrown(error: impl StdError + Send + Sync + 'static) -> Throwable {
    Arc::new(error)
}

/// `new JsonResponse($data)`.
fn json_response(data: PhpArray) -> StdResult<ControllerResult, Throwable> {
    let response = JsonResponse::new(Value::Array(data), 200, Vec::<(&str, &str)>::new(), false)
        .map_err(thrown)?;
    Ok(ControllerResult::Response(Handle::new(Response::from(
        response,
    ))))
}

/// `FrameworkAppKernel::turboRequest(Request $request)`.
fn turbo_request(arguments: &[Value]) -> StdResult<ControllerResult, Throwable> {
    let request = arguments.first().and_then(as_request).ok_or_else(|| {
        PhpException::new(PhpClass::Error, "The request argument is missing.").throwable()
    })?;
    let format = request
        .with_mut(|r| r.get_preferred_format(None))
        .map_err(thrown)?;
    json_response(php_array![
        "preferred_format" => format.map_or(Value::Null, Value::String),
    ])
}

/// `FrameworkAppKernel::turboFrameRequest(TurboFrame $turboFrame)`.
fn turbo_frame_request(arguments: &[Value]) -> StdResult<ControllerResult, Throwable> {
    let turbo_frame = arguments.first().and_then(turbo_frame_of).ok_or_else(|| {
        PhpException::new(PhpClass::Error, "The turboFrame argument is missing.").throwable()
    })?;
    json_response(php_array![
        "turbo_is_frame_request" => turbo_frame.is_frame_request(),
        "turbo_frame_request_id" => turbo_frame
            .get_request_id()
            .map_or(Value::Null, Value::String),
    ])
}

/// A method of the kernel, `name($parameters)`, that runs `body`.
fn method(
    name: &str,
    parameters: Vec<Parameter>,
    body: fn(&[Value]) -> StdResult<ControllerResult, Throwable>,
) -> Method {
    let full_name = format!("{KERNEL_CLASS}::{name}");
    let message = format!("Non-static method {full_name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&full_name)
    .with_parameters(parameters);
    Method::new(name, unbound).with_this(move |_, arguments| body(arguments))
}

/// Declares the program of this thread: the kernel's controllers.
pub fn declare_program() {
    let mut classes = HttpClassRegistry::new();
    classes
        .declare_class(
            Class::new(KERNEL_CLASS)
                .with_method(method(
                    "turboRequest",
                    vec![Parameter::new("request").typed(REQUEST)],
                    turbo_request,
                ))
                .with_method(method(
                    "turboFrameRequest",
                    vec![Parameter::new("turboFrame").typed(TurboFrame::CLASS)],
                    turbo_frame_request,
                )),
        )
        .expect("kernel class");
    program::declare(Program::new(classes, Registry::default()));
}

/// `final class FrameworkAppKernel extends Kernel { use MicroKernelTrait; }`.
pub struct FrameworkAppKernel {
    pub classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for FrameworkAppKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    fn methods(&self) -> Vec<String> {
        vec!["turboRequest".to_owned(), "turboFrameRequest".to_owned()]
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(PHP_PROJECT_DIR.to_owned())
    }

    fn get_cache_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/cache/{}", *ROOT, kernel.get_environment()))
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/logs", *ROOT)))
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(self.platform())),
            Arc::new(TwigBundle::new()),
            Arc::new(MercureBundle::new()),
            Arc::new(StimulusBundle::new()),
            Arc::new(TwigComponentBundle::new()),
            Arc::new(TurboBundle::new()),
        ])
    }

    fn configure_container(
        &self,
        kernel: &MicroAppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        container.extension(
            "framework",
            php_array![
                "secret" => "ChangeMe",
                "test" => kernel.get_environment() == "test",
                "router" => php_array!["utf8" => true],
                "http_method_override" => false,
                "handle_all_throwables" => true,
                "php_errors" => php_array!["log" => true],
            ],
            false,
        )?;
        let default = php_array![
            "url" => "http://127.0.0.1:3000/.well-known/mercure",
            "jwt" => "eyJhbGciOiJIUzI1NiJ9.eyJtZXJjdXJlIjp7InB1Ymxpc2giOlsiKiJdfX0.vhMwOaN5K68BTIhWokMLOeOJO4EPfT64brd8euJOA4M",
        ];
        let mut legacy = default.clone();
        legacy.insert("protocol_version", Value::from("0.x"));
        // A secret, and not a token, so that the hub can create the authorization cookie of private stream sources
        legacy.insert(
            "jwt",
            Value::Array(
                php_array!["secret" => "!ChangeThisMercureHubJWTSecretKey!", "publish" => "*"],
            ),
        );
        let hubs = php_array![
            "default" => default,
            "legacy" => legacy,
            "v1" => php_array![
                "url" => "http://127.0.0.1:3000/.well-known/mercure",
                "protocol_version" => "1.0",
                "jwt" => php_array![
                    "secret" => "!ChangeThisMercureHubJWTSecretKey!",
                    "publish" => "*",
                    "claims" => php_array![
                        "iss" => "https://example.com",
                        "sub" => "test",
                        "client_id" => "test",
                    ],
                ],
            ],
        ];
        container.extension("mercure", php_array!["hubs" => hubs], false)?;
        container.extension(
            "twig_component",
            php_array![
                "defaults" => PhpArray::new(),
                "anonymous_template_directory" => "components",
            ],
            false,
        )?;
        Ok(())
    }

    fn configure_routes(
        &self,
        _kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> StdResult<(), ConfigError> {
        routes
            .add("turbo_request", "/turboRequest")?
            .controller("kernel::turboRequest")?;
        routes
            .add("turbo_frame_request", "/turboFrameRequest")?
            .controller("kernel::turboFrameRequest")?;
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `new FrameworkAppKernel($environment, $debug)`, after [`install()`]
/// and [`declare_program()`].
pub fn kernel(environment: &str, debug: bool) -> Result<BootedKernel> {
    install();
    declare_program();
    let kernel: Arc<MicroAppKernel<FrameworkAppKernel>> = AbstractKernel::with_globals(
        environment,
        debug,
        Kernel::wrap(MicroKernel::new(FrameworkAppKernel {
            classes: Arc::new(classes()),
        })),
        Arc::new(Mutex::new(Globals::new())),
    )?;
    Ok(kernel)
}

/// A test class that extends `KernelTestCase` or `WebTestCase`, with
/// `KERNEL_CLASS` set to `FrameworkAppKernel` (upstream's
/// phpunit.dist.xml).
pub struct Hooks(pub &'static str);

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
        (class == KERNEL_CLASS).then(|| kernel(environment, debug))
    }
}

/// The `KernelTestCase` of the test class `class`.
pub fn kernel_test_case(class: &'static str) -> KernelTestCase<Hooks> {
    KernelTestCase::with_globals(Hooks(class), Arc::new(Mutex::new(Globals::new())))
}

/// One kernel at a time: the kernels share `ROOT/cache`, as PHPUnit
/// runs one test at a time.
#[expect(
    clippy::disallowed_methods,
    reason = "a test that failed holding the lock leaves nothing to undo"
)]
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}
