//! The constructors of the bundle's services, as the container makes
//! them: the route loader, the controller and the response listener.
//!
//! The listener is an event-dispatcher `CallableObject` whose
//! `__invoke` takes the `ResponseEvent`; its `$urlGenerator` is the
//! `router` service, called through PHP's `generate()`.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::reflection::engine::call;
use php_value::value::new_object;
use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind, Result as DiResult};
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, Throwable as DispatcherThrowable,
    UndefinedMethod,
};
use symfony_http_kernel::controller::{
    Controller, ControllerResult, Parameter, REQUEST_CLASS, as_request,
};
use symfony_http_kernel::controller_resolver::{Class, Method};
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_routing::route_collection::RouteCollectionObject;

use crate::controller::inspector_controller::{CLASS as INSPECTOR_CONTROLLER, InspectorController};
use crate::error::Error;
use crate::event_listener::inject_inspector_listener::{
    CLASS as INJECT_INSPECTOR_LISTENER, InjectInspectorListener, UrlGeneratorInterface,
};
use crate::routing::inspector_route_loader::{
    CLASS as INSPECTOR_ROUTE_LOADER, InspectorRouteLoader,
};

/// A PHP exception for an error of this crate.
fn thrown(error: &Error) -> Thrown {
    Thrown::new(error.class.clone(), error.message.clone(), 0)
}

/// The `InspectorRouteLoader` service.
#[derive(Debug)]
pub struct InspectorRouteLoaderObject(pub InspectorRouteLoader);

impl PhpObject for InspectorRouteLoaderObject {
    fn class(&self) -> &str {
        INSPECTOR_ROUTE_LOADER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("__invoke") {
            return None;
        }
        Some(
            self.0
                .invoke()
                .map(|routes| RouteCollectionObject::new(routes).to_value())
                .map_err(|e| thrown(&e)),
        )
    }
}

/// The `InspectorController` service.
#[derive(Debug, Default)]
pub struct InspectorControllerObject(pub InspectorController);

impl PhpObject for InspectorControllerObject {
    fn class(&self) -> &str {
        INSPECTOR_CONTROLLER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `new \TypeError(...)` for an argument of the wrong type.
fn controller_type_error(name: &str, expected: &str, value: &Value) -> Throwable {
    Arc::new(Thrown::new(
        "TypeError",
        format!(
            "{INSPECTOR_CONTROLLER}::__invoke(): Argument #1 (${name}) must be of type {expected}, {} given",
            value.debug_type()
        ),
        0,
    ))
}

/// The controller class with its `__invoke(Request $request)` method,
/// for the http-kernel program.
#[must_use]
pub fn declare_controller_class() -> Class {
    let unbound = Controller::new(|_| {
        Err(Arc::new(Thrown::new(
            "Error",
            format!(
                "Non-static method {INSPECTOR_CONTROLLER}::__invoke() cannot be called statically"
            ),
            0,
        )) as Throwable)
    })
    .with_name(format!("{INSPECTOR_CONTROLLER}::__invoke"))
    .with_parameters(vec![Parameter::new("request").typed(REQUEST_CLASS)]);
    Class::new(INSPECTOR_CONTROLLER).with_method(Method::new("__invoke", unbound).with_this(
        |_this, arguments| {
            let request = arguments.first().cloned().unwrap_or(Value::Null);
            let handle = as_request(&request)
                .ok_or_else(|| controller_type_error("request", REQUEST_CLASS, &request))?;
            let response = handle
                .with_mut(|request| InspectorController.invoke(request))
                .map_err(|e| Arc::new(thrown(&e)) as Throwable)?;
            Ok(ControllerResult::Response(php_value::Handle::new(response)))
        },
    ))
}

/// The `router` service as the listener's URL generator.
#[derive(Debug)]
pub struct RouterUrlGenerator(pub Value);

impl UrlGeneratorInterface for RouterUrlGenerator {
    fn generate(&self, name: &str) -> Result<String, Error> {
        let Value::Object(router) = &self.0 else {
            return Err(Error::new(
                "Error",
                format!(
                    "Call to a member function generate() on {}",
                    self.0.debug_type()
                ),
            ));
        };
        let url = call(router, "generate", &[Value::from(name)])?;
        Ok(url
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()))
    }
}

/// The `InjectInspectorListener` service's listener.
#[derive(Debug)]
pub struct InjectInspectorListenerCallable(pub InjectInspectorListener);

impl Callable for InjectInspectorListenerCallable {
    fn class(&self) -> &'static str {
        INJECT_INSPECTOR_LISTENER
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), DispatcherThrowable> {
        if !method.eq_ignore_ascii_case("__invoke") {
            return Err(UndefinedMethod::error(INJECT_INSPECTOR_LISTENER, method));
        }
        let given = event.class();
        let event = event.downcast_mut::<ResponseEvent>().ok_or_else(|| {
            DispatcherThrowable::from(format!(
                "{INJECT_INSPECTOR_LISTENER}::__invoke(): Argument #1 ($event) must be of type {}, {given} given",
                ResponseEvent::CLASS
            ))
        })?;
        self.0
            .invoke(event)
            .map_err(|e| DispatcherThrowable::from(Box::new(thrown(&e))))
    }
}

/// The argument at `position` or named `name` (with or without `$`).
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .or_else(|| arguments.get(&Key::from(format!("${name}"))))
        .cloned()
        .unwrap_or(Value::Null)
}

/// `new InspectorRouteLoader($enabled)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a service constructor"
)]
fn new_route_loader(arguments: &PhpArray) -> DiResult<Value> {
    let enabled = argument(arguments, 0, "enabled").is_truthy();
    Ok(Value::Object(new_object(InspectorRouteLoaderObject(
        InspectorRouteLoader::new(enabled),
    ))))
}

/// `new InspectorController()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a service constructor"
)]
fn new_controller(_arguments: &PhpArray) -> DiResult<Value> {
    Ok(Value::Object(new_object(
        InspectorControllerObject::default(),
    )))
}

/// `new InjectInspectorListener($urlGenerator, $enabled, $config,
/// $excludePaths)`.
fn new_listener(arguments: &PhpArray) -> DiResult<Value> {
    let url_generator = argument(arguments, 0, "urlGenerator");
    if url_generator.as_object().is_none() {
        return Err(DiError::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{INJECT_INSPECTOR_LISTENER}::__construct(): Argument #1 ($urlGenerator) must be of type Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface, {} given",
                url_generator.debug_type()
            ),
        ));
    }
    let enabled = argument(arguments, 1, "enabled").is_truthy();
    let config = argument(arguments, 2, "config");
    let exclude_paths = match argument(arguments, 3, "excludePaths") {
        Value::Array(paths) => paths
            .values()
            .filter_map(Value::to_php_string)
            .map(|s| s.to_string_lossy().into_owned())
            .collect(),
        _ => Vec::new(),
    };
    let listener = InjectInspectorListener::new(
        Arc::new(RouterUrlGenerator(url_generator)),
        enabled,
        config,
        exclude_paths,
    );
    Ok(CallableObject::new(Arc::new(InjectInspectorListenerCallable(listener))).into_value())
}

/// A class's Rust constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Gives the package's service classes their Rust constructors (the
/// metadata the registry already has, recorded from PHP, is kept).
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 3] = [
        (INSPECTOR_ROUTE_LOADER, new_route_loader),
        (INSPECTOR_CONTROLLER, new_controller),
        (INJECT_INSPECTOR_LISTENER, new_listener),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
