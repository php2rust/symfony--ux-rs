//! The bundle's services as PHP objects, and their constructors.
//!
//! A container made by symfony-rs's `ContainerBuilder` holds PHP values.
//! [`register_classes`] declares the classes the bundle's definitions
//! name, with their constructors: the two request listeners (event
//! dispatcher `CallableObject`s), the configuration builder (its `add()`
//! takes the configurations the compiler pass's factories return), the
//! command, the Twig extension, the navigator and the controller of the
//! historical locations.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc, Rc for twig), as PHP shares objects"
)]

use std::rc::Rc;
use std::sync::Arc;

use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_console::application::SharedCommand;
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, Throwable as DispatcherThrowable,
    UndefinedMethod,
};
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::event::RequestEvent;
use symfony_routing::dependency_injection::router_object::RouterObject;
use symfony_routing::url_generator::ReferenceType;
use symfony_twig_bridge::service::ExtensionObject;
use twig::extension::Extension;

use crate::command::build_configurations_command::{
    BuildConfigurationsCommand, CLASS as BUILD_CONFIGURATIONS_COMMAND,
};
use crate::configuration::{CONFIGURATION_CLASS as CONFIGURATION, Configuration};
use crate::configuration_builder::{CLASS as CONFIGURATION_BUILDER, ConfigurationBuilder};
use crate::controller::historical_location_controller::{
    CLASS as HISTORICAL_LOCATION_CONTROLLER, HistoricalLocationController,
};
use crate::error::Error;
use crate::event_listener::dev_server_event_listener::{
    CLASS as DEV_SERVER_EVENT_LISTENER, DevServerEventListener,
};
use crate::event_listener::native_listener::{CLASS as NATIVE_LISTENER, NativeListener};
use crate::navigation::NativeNavigator;
use crate::navigation::native_navigator::CLASS as NATIVE_NAVIGATOR;
use crate::twig::native_extension::{CLASS as NATIVE_EXTENSION, NativeExtension};

/// `RequestStack::class`.
const REQUEST_STACK: &str = "Symfony\\Component\\HttpFoundation\\RequestStack";

/// A PHP exception for an error of this crate.
fn thrown(error: &Error) -> Thrown {
    Thrown::new(error.class.clone(), error.message.clone(), 0)
}

/// The `TypeError` of argument `position` (1-based) of `class::method()`.
fn type_error(
    class: &str,
    method: &str,
    position: usize,
    name: &str,
    types: &str,
    value: &Value,
) -> String {
    format!(
        "{class}::{method}(): Argument #{position} (${name}) must be of type {types}, {} given",
        value.debug_type()
    )
}

/// The constructor's `TypeError` as a container error.
fn constructor_type_error(
    class: &str,
    position: usize,
    name: &str,
    types: &str,
    value: &Value,
) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        type_error(class, "__construct", position, name, types, value),
    )
}

/// The argument at `position` (0-based) or named `name` (with or
/// without `$`); `null` when it was not passed.
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .or_else(|| arguments.get(&Key::from(format!("${name}"))))
        .cloned()
        .unwrap_or(Value::Null)
}

// ----- Configuration -----

/// A `Configuration` object, as a provider's method returns it.
#[derive(Debug, Clone)]
pub struct ConfigurationObject(pub Arc<Configuration>);

impl ConfigurationObject {
    /// The PHP value of `configuration`.
    #[must_use]
    pub fn value(configuration: Arc<Configuration>) -> Value {
        Value::new_object(Self(configuration))
    }
}

impl PhpObject for ConfigurationObject {
    fn class(&self) -> &str {
        CONFIGURATION
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["toArray".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("toArray")
            .then(|| Ok(Value::Array(self.0.to_array())))
    }
}

/// The configuration a PHP value holds.
#[must_use]
pub fn configuration_of(value: &Value) -> Option<Arc<Configuration>> {
    value
        .as_object()?
        .downcast_ref::<ConfigurationObject>()
        .map(|object| Arc::clone(&object.0))
}

// ----- ConfigurationBuilder -----

/// The `.ux_native.configuration_builder` service.
#[derive(Debug, Clone)]
pub struct ConfigurationBuilderObject(pub Arc<ConfigurationBuilder>);

impl PhpObject for ConfigurationBuilderObject {
    fn class(&self) -> &str {
        CONFIGURATION_BUILDER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["add", "has", "get", "build"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let string = |position: usize, name: &str, method: &str| {
            let value = arguments.get(position).cloned().unwrap_or(Value::Null);
            value
                .to_php_string()
                .filter(|_| matches!(value, Value::String(_)))
                .map(|s| s.to_string_lossy().into_owned())
                .ok_or_else(|| {
                    Thrown::new(
                        "TypeError",
                        type_error(
                            CONFIGURATION_BUILDER,
                            method,
                            position + 1,
                            name,
                            "string",
                            &value,
                        ),
                        0,
                    )
                })
        };
        match name.to_ascii_lowercase().as_str() {
            "add" => Some((|| {
                let url = string(0, "url", "add")?;
                let value = arguments.get(1).cloned().unwrap_or(Value::Null);
                let configuration = configuration_of(&value).ok_or_else(|| {
                    Thrown::new(
                        "TypeError",
                        type_error(
                            CONFIGURATION_BUILDER,
                            "add",
                            2,
                            "configuration",
                            CONFIGURATION,
                            &value,
                        ),
                        0,
                    )
                })?;
                self.0.add(&url, configuration);
                Ok(Value::Null)
            })()),
            "has" => Some(string(0, "url", "has").map(|url| Value::Bool(self.0.has(&url)))),
            "get" => Some((|| {
                let path_info = string(0, "pathInfo", "get")?;
                let configuration = self.0.get(&path_info).map_err(|e| thrown(&e))?;
                Ok(ConfigurationObject::value(configuration))
            })()),
            "build" => Some(self.0.build().map(|()| Value::Null).map_err(|e| thrown(&e))),
            _ => None,
        }
    }
}

/// The configuration builder a PHP value holds.
#[must_use]
pub fn configuration_builder_of(value: &Value) -> Option<Arc<ConfigurationBuilder>> {
    value
        .as_object()?
        .downcast_ref::<ConfigurationBuilderObject>()
        .map(|object| Arc::clone(&object.0))
}

/// `new ConfigurationBuilder($outputDir)`.
fn new_configuration_builder(arguments: &PhpArray) -> DiResult<Value> {
    let output_dir = argument(arguments, 0, "outputDir");
    let Value::String(dir) = &output_dir else {
        return Err(constructor_type_error(
            CONFIGURATION_BUILDER,
            1,
            "outputDir",
            "string",
            &output_dir,
        ));
    };
    Ok(Value::new_object(ConfigurationBuilderObject(Arc::new(
        ConfigurationBuilder::new(dir.to_string_lossy().into_owned()),
    ))))
}

/// The `ConfigurationBuilder` argument at `position` of `class`'s
/// constructor.
fn builder_argument(arguments: &PhpArray, class: &str) -> DiResult<Arc<ConfigurationBuilder>> {
    let value = argument(arguments, 0, "configurationBuilder");
    configuration_builder_of(&value).ok_or_else(|| {
        constructor_type_error(
            class,
            1,
            "configurationBuilder",
            CONFIGURATION_BUILDER,
            &value,
        )
    })
}

// ----- Listeners -----

/// The `RequestEvent` the listener `class` is called with.
fn request_event<'a>(
    class: &str,
    event: &'a mut dyn EventObject,
) -> Result<&'a mut RequestEvent, DispatcherThrowable> {
    let given = event.class().to_owned();
    event.downcast_mut::<RequestEvent>().ok_or_else(|| {
        DispatcherThrowable::from(format!(
            "{class}::onKernelRequest(): Argument #1 ($event) must be of type {}, {given} given",
            RequestEvent::CLASS
        ))
    })
}

/// The `.ux_native.listener.native_listener` service's listener.
#[derive(Debug, Default)]
pub struct NativeListenerCallable(pub NativeListener);

impl Callable for NativeListenerCallable {
    fn class(&self) -> &'static str {
        NATIVE_LISTENER
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), DispatcherThrowable> {
        if !method.eq_ignore_ascii_case("onKernelRequest") {
            return Err(UndefinedMethod::error(NATIVE_LISTENER, method));
        }
        self.0
            .on_kernel_request(request_event(NATIVE_LISTENER, event)?);
        Ok(())
    }
}

/// `new NativeListener()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a class constructor"
)]
fn new_native_listener(_arguments: &PhpArray) -> DiResult<Value> {
    Ok(CallableObject::new(Arc::new(NativeListenerCallable::default())).into_value())
}

/// The `.ux_native.listener.dev_server_listener` service's listener.
#[derive(Debug)]
pub struct DevServerEventListenerCallable(pub DevServerEventListener);

impl Callable for DevServerEventListenerCallable {
    fn class(&self) -> &'static str {
        DEV_SERVER_EVENT_LISTENER
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), DispatcherThrowable> {
        if !method.eq_ignore_ascii_case("onKernelRequest") {
            return Err(UndefinedMethod::error(DEV_SERVER_EVENT_LISTENER, method));
        }
        self.0
            .on_kernel_request(request_event(DEV_SERVER_EVENT_LISTENER, event)?)
            .map_err(|e| DispatcherThrowable::from(Box::new(thrown(&e))))
    }
}

/// `new DevServerEventListener($configurationBuilder)`.
fn new_dev_server_event_listener(arguments: &PhpArray) -> DiResult<Value> {
    let builder = builder_argument(arguments, DEV_SERVER_EVENT_LISTENER)?;
    Ok(CallableObject::new(Arc::new(DevServerEventListenerCallable(
        DevServerEventListener::new(builder),
    )))
    .into_value())
}

// ----- Command, Twig extension -----

/// `new BuildConfigurationsCommand($configurationBuilder)`.
fn new_build_configurations_command(arguments: &PhpArray) -> DiResult<Value> {
    let builder = builder_argument(arguments, BUILD_CONFIGURATIONS_COMMAND)?;
    let command = BuildConfigurationsCommand::command(builder)
        .map_err(|e| DiError::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
    Ok(SharedCommand::new(command).to_value())
}

/// `new NativeExtension($requestStack)`.
fn new_native_extension(arguments: &PhpArray) -> DiResult<Value> {
    let value = argument(arguments, 0, "requestStack");
    let request_stack = RequestStackObject::stack(&value).ok_or_else(|| {
        constructor_type_error(NATIVE_EXTENSION, 1, "requestStack", REQUEST_STACK, &value)
    })?;
    Ok(ExtensionObject::value(NATIVE_EXTENSION, move || {
        let extension: Rc<dyn Extension> = Rc::new(NativeExtension::new(request_stack.clone()));
        Ok(extension)
    }))
}

// ----- Navigation -----

/// The `ux_native.navigator` service: a controller's `NativeNavigator`
/// argument. [`NativeNavigatorObject::of`] gives the navigator.
#[derive(Debug, Clone)]
pub struct NativeNavigatorObject(pub Arc<NativeNavigator>);

impl NativeNavigatorObject {
    /// The navigator a PHP value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<NativeNavigator>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.0))
    }
}

impl PhpObject for NativeNavigatorObject {
    fn class(&self) -> &str {
        NATIVE_NAVIGATOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["isNative".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("isNative")
            .then(|| Ok(Value::Bool(self.0.is_native())))
    }
}

/// `UrlGeneratorInterface::class`.
const URL_GENERATOR_INTERFACE: &str =
    "Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface";

/// `new NativeNavigator($requestStack, $urlGenerator)`.
fn new_native_navigator(arguments: &PhpArray) -> DiResult<Value> {
    let value = argument(arguments, 0, "requestStack");
    let request_stack = RequestStackObject::stack(&value).ok_or_else(|| {
        constructor_type_error(NATIVE_NAVIGATOR, 1, "requestStack", REQUEST_STACK, &value)
    })?;
    let value = argument(arguments, 1, "urlGenerator");
    let router = RouterObject::of(&value).ok_or_else(|| {
        constructor_type_error(
            NATIVE_NAVIGATOR,
            2,
            "urlGenerator",
            URL_GENERATOR_INTERFACE,
            &value,
        )
    })?;
    let navigator = NativeNavigator::new(
        request_stack,
        Box::new(move |name, parameters| {
            router
                .lock()
                .generate(name.as_bytes(), parameters, ReferenceType::AbsolutePath)
                .map(|url| url.to_string_lossy().into_owned())
                .map_err(|e| Error::new(e.class(), String::from_utf8_lossy(e.message())))
        }),
    );
    Ok(Value::new_object(NativeNavigatorObject(Arc::new(
        navigator,
    ))))
}

/// `new HistoricalLocationController()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a class constructor"
)]
fn new_historical_location_controller(_arguments: &PhpArray) -> DiResult<Value> {
    Ok(Value::new_object(HistoricalLocationController))
}

/// A class's Rust constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Gives the bundle's service classes their Rust constructors (the
/// metadata the registry already has, recorded from PHP, is kept).
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 7] = [
        (NATIVE_LISTENER, new_native_listener),
        (DEV_SERVER_EVENT_LISTENER, new_dev_server_event_listener),
        (CONFIGURATION_BUILDER, new_configuration_builder),
        (
            BUILD_CONFIGURATIONS_COMMAND,
            new_build_configurations_command,
        ),
        (NATIVE_EXTENSION, new_native_extension),
        (NATIVE_NAVIGATOR, new_native_navigator),
        (
            HISTORICAL_LOCATION_CONTROLLER,
            new_historical_location_controller,
        ),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
