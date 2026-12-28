//! The test kernel's controllers (`kernel::index`,
//! `kernel::renderTemplate`, `kernel::renderNamespacedTemplate`) and the
//! fixture components' actions, as the http-kernel program of the thread
//! that handles the requests.
//!
//! Upstream: symfony/ux-live-component tests/Fixtures/Kernel.php

#![expect(
    clippy::disallowed_types,
    reason = "http-kernel throwables are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::constants::Registry;
use php_value::ops::{to_float, to_int};
use php_value::vectors::decode;
use php_value::{Handle, Key, PhpArray, PhpString, Thrown, Value};
use serde_json::Value as Json;
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::exception::Error as FormError;
use symfony_form::extension::core::types::form_type;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::program::{self, Program};
use symfony_http_kernel::query_parameter_value_resolver::MapQueryParameter;
use symfony_security_http::attribute::current_user::{CURRENT_USER, CurrentUser};
use symfony_security_http::attribute::is_granted::{IS_GRANTED, IsGranted};
use symfony_ux_live_component::controller::batch_action_controller;
use symfony_ux_live_component::exception::http_exception;

use crate::download_components::ResponseValue;
use crate::kernel_components;
use crate::test_kernel::KERNEL_CLASS;

/// `FilesystemLoader::MAIN_NAMESPACE`.
const MAIN_NAMESPACE: &str = "__main__";

fn throwable(thrown: Thrown) -> Throwable {
    // the UnprocessableEntityHttpException of a form component
    match http_exception(&thrown) {
        Some(http) => Arc::new(http),
        None => Arc::new(thrown),
    }
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Throwable> {
    let Value::Object(target) = object else {
        return Err(throwable(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                object.debug_type()
            ),
            0,
        )));
    };
    target
        .call_method(method, arguments)
        .unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                format!("Call to undefined method {}::{method}()", target.class()),
                0,
            ))
        })
        .map_err(throwable)
}

/// `new Response($content)`.
fn response(content: impl Into<PhpString>) -> Result<ControllerResult, Throwable> {
    let response = Response::new(Some(content.into()), 200, ResponseHeaderBag::empty())
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// `$twig ??= $this->container->get('twig'); return new
/// Response($twig->render($name));`.
fn render(
    kernel: &Value,
    twig: Option<&Value>,
    name: String,
) -> Result<ControllerResult, Throwable> {
    let twig = if let Some(twig) = twig.filter(|twig| !twig.is_null()) {
        twig.clone()
    } else {
        let container = call(kernel, "getContainer", &[])?;
        call(&container, "get", &[Value::from("twig")])?
    };
    let html = call(&twig, "render", &[Value::from(name)])?;
    response(html.to_php_string().unwrap_or_default())
}

/// The `$template` argument.
fn template(arguments: &[Value]) -> String {
    arguments
        .first()
        .and_then(Value::to_php_string)
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// A method of the kernel, run on the `kernel` service.
fn method(
    name: &'static str,
    parameters: Vec<Parameter>,
    body: impl Fn(&Value, &[Value]) -> Result<ControllerResult, Throwable> + Send + Sync + 'static,
) -> Method {
    let unbound = Controller::new(move |_| {
        Err(throwable(Thrown::new(
            "Error",
            format!("Non-static method {KERNEL_CLASS}::{name}() cannot be called statically"),
            0,
        )))
    })
    .with_name(format!("{KERNEL_CLASS}::{name}"))
    .with_parameters(parameters);
    Method::new(name, unbound).with_this(body)
}

/// `string $template, ?Environment $twig = null`.
fn template_parameters() -> Vec<Parameter> {
    vec![
        Parameter::new("template").typed("string"),
        Parameter::new("twig")
            .typed("Twig\\Environment")
            .nullable()
            .with_default(Value::Null),
    ]
}

/// `submitCsrfForm(Request $request)`: an empty form that handles the
/// request, 200 if it is submitted and valid, else 422.
fn submit_csrf_form(kernel: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let form_error = |e: &FormError| throwable(e.to_thrown());
    let request = arguments
        .first()
        .and_then(as_request)
        .expect("submitCsrfForm() gets the request");
    // a real application has a session started: the stateless CSRF
    // strategy is stored in it
    request
        .with_mut(Request::get_session)
        .and_then(|session| session.set("started", Value::Bool(true)))
        .map_err(|e| Arc::new(e) as Throwable)?;

    let container = call(kernel, "getContainer", &[])?;
    let container = call(&container, "get", &[Value::from("test.service_container")])?;
    let factory = call(&container, "get", &[Value::from("form.factory")])?;
    let form = form_factory_of(&factory)
        .expect("form.factory")
        .create(form_type::CLASS, Value::Null, PhpArray::new())
        .map_err(|e| form_error(&e))?;
    form.handle_request(&RequestObject::value(request))
        .map_err(|e| form_error(&e))?;
    let valid = form.is_submitted() && form.is_valid().map_err(|e| form_error(&e))?;

    let response = Response::new(
        Some(PhpString::from("")),
        if valid { 200 } else { 422 },
        ResponseHeaderBag::empty(),
    )
    .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// The kernel class with its controller methods.
fn kernel_class() -> Class {
    Class::new(KERNEL_CLASS)
        .with_method(method("index", Vec::new(), |_, _| response("index")))
        .with_method(method(
            "submitCsrfForm",
            vec![Parameter::new("request").typed("Symfony\\Component\\HttpFoundation\\Request")],
            submit_csrf_form,
        ))
        .with_method(method(
            "renderTemplate",
            template_parameters(),
            |kernel, arguments| {
                render(
                    kernel,
                    arguments.get(1),
                    format!("{}.html.twig", template(arguments)),
                )
            },
        ))
        .with_method(method(
            "renderNamespacedTemplate",
            template_parameters(),
            |kernel, arguments| {
                render(
                    kernel,
                    arguments.get(1),
                    format!("@{MAIN_NAMESPACE}/{}.html.twig", template(arguments)),
                )
            },
        ))
}

/// The recorded attributes of a class, method or parameter that the
/// request handling reads, as objects: Security's `#[IsGranted]` and
/// `#[CurrentUser]`. The others are read from the components' metadata.
fn attribute_objects(json: &Json) -> Vec<Value> {
    kernel_components::attributes(json)
        .into_iter()
        .filter_map(|(class, arguments)| match class.as_str() {
            CURRENT_USER => Some(CurrentUser::new().object()),
            IS_GRANTED => {
                let named = |name| {
                    kernel_components::named(&arguments, &["attribute", "subject"], name).cloned()
                };
                let mut is_granted = IsGranted::new(named("attribute").expect("attribute"));
                if let Some(subject) = named("subject") {
                    is_granted = is_granted.with_subject(subject);
                }
                Some(is_granted.object())
            }
            MapQueryParameter::CLASS => {
                let mut map = MapQueryParameter::new();
                if let Some(status) = arguments.get(&Key::from("validationFailedStatusCode")) {
                    map.validation_failed_status_code = to_int(status);
                }
                Some(map.object())
            }
            _ => None,
        })
        .collect()
}

/// A recorded parameter of a fixture component's method.
fn parameter(json: &Json) -> Parameter {
    let mut parameter = Parameter::new(json["name"].as_str().expect("parameter name"))
        .with_attributes(attribute_objects(json));
    if let Some(ty) = json["type"].as_str() {
        match ty.strip_prefix('?') {
            Some(ty) => parameter = parameter.typed(ty).nullable(),
            None => parameter = parameter.typed(ty),
        }
    }
    if json["optional"].as_bool() == Some(true) {
        let default = if json["default"].is_null() {
            Value::Null
        } else {
            decode(&json["default"]).expect("parameter default")
        };
        parameter = parameter.with_default(default);
    }
    parameter
}

/// An argument as PHP passes it to a parameter of a scalar type
/// (`int`, `float`, `string`, `bool`), outside strict mode.
fn coerce(argument: &Value, ty: Option<&str>) -> Value {
    let ty = ty.map(|ty| ty.trim_start_matches('?'));
    match (ty, argument) {
        (Some("int"), Value::String(_) | Value::Float(_) | Value::Bool(_)) => {
            Value::Int(to_int(argument))
        }
        (Some("float"), Value::String(_) | Value::Int(_) | Value::Bool(_)) => {
            Value::Float(to_float(argument))
        }
        (Some("string"), Value::Int(_) | Value::Float(_)) => argument
            .to_php_string()
            .map_or_else(|| argument.clone(), Value::String),
        (Some("bool"), Value::String(_) | Value::Int(_) | Value::Float(_)) => {
            Value::Bool(argument.is_truthy())
        }
        _ => argument.clone(),
    }
}

/// The fixture component `class` with its public methods (its parents'
/// too), each running on the component object.
fn component_class(class: &'static str) -> Class {
    kernel_components::methods(class)
        .into_iter()
        .filter(|method| {
            method["visibility"].as_str() == Some("public")
                && method["static"].as_bool() != Some(true)
        })
        .fold(Class::new(class), |declared, method| {
            let name = method["name"].as_str().expect("method name");
            let parameters = method["parameters"]
                .as_array()
                .into_iter()
                .flatten()
                .map(parameter);
            let types: Vec<Option<String>> = method["parameters"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|parameter| parameter["type"].as_str().map(str::to_owned))
                .collect();
            let unbound = Controller::new(move |_| {
                Err(throwable(Thrown::new(
                    "Error",
                    format!("Non-static method {class}::{name}() cannot be called statically"),
                    0,
                )))
            })
            .with_name(format!("{class}::{name}"))
            .with_parameters(parameters)
            .with_attributes(
                attribute_objects(kernel_components::recorded(class))
                    .into_iter()
                    .chain(attribute_objects(method)),
            );
            declared.with_method(Method::new(name, unbound).with_this(
                move |component, arguments| {
                    let arguments: Vec<Value> = arguments
                        .iter()
                        .enumerate()
                        .map(|(at, argument)| {
                            coerce(argument, types.get(at).and_then(Option::as_deref))
                        })
                        .collect();
                    let result = call(component, name, &arguments)?;
                    // a response the method returns is the controller's
                    Ok(result
                        .as_object()
                        .and_then(|o| o.downcast_ref::<ResponseValue>())
                        .map_or_else(
                            || ControllerResult::Value(result.clone()),
                            |response| ControllerResult::Response(response.0.clone()),
                        ))
                },
            ))
        })
}

/// Declares the program of this thread: the kernel's controllers and the
/// fixture components (their actions are controllers).
pub fn declare() {
    let mut classes = ClassRegistry::new();
    classes.declare_class(kernel_class()).expect("kernel class");
    for class in kernel_components::component_names() {
        classes
            .declare_class(component_class(class))
            .expect("component class");
    }
    classes
        .declare_class(batch_action_controller::declare_class())
        .expect("batch action controller class");
    program::declare(Program::new(classes, Registry::default()));
}
