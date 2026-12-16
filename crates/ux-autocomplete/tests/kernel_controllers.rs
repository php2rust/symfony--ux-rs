//! The test kernel's `kernel::testForm` controller and the bundle's
//! autocomplete controllers, as the http-kernel program of the thread that
//! handles the requests.
//!
//! Upstream: symfony/ux-autocomplete tests/Fixtures/Kernel.php

#![expect(
    clippy::disallowed_types,
    reason = "http-kernel throwables are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::constants::Registry;
use php_value::{Handle, PhpArray, PhpString, Thrown, Value};
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::form_view::view_object;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::program::{self, Program};
use symfony_ux_autocomplete::dependency_injection::service_objects::declare_controller_classes;

use crate::fixtures::form::PRODUCT_TYPE;
use crate::test_kernel::KERNEL_CLASS;

/// A PHP error as a throwable.
fn throwable(thrown: Thrown) -> Throwable {
    Arc::new(thrown)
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

/// A form error as a throwable.
fn form_error(error: &symfony_form::Error) -> Throwable {
    throwable(Thrown::new("Exception", error.to_string(), 0))
}

/// `testForm(FormFactoryInterface $formFactory, Environment $twig,
/// Request $request)`: renders `form.html.twig` with the `ProductType`
/// form that handled the request.
fn test_form(arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let argument = |index: usize| arguments.get(index).cloned().unwrap_or(Value::Null);
    let form_factory = form_factory_of(&argument(0)).ok_or_else(|| {
        throwable(Thrown::new(
            "TypeError",
            "no FormFactoryInterface argument",
            0,
        ))
    })?;
    let form = form_factory
        .create(PRODUCT_TYPE, Value::Null, PhpArray::new())
        .map_err(|e| form_error(&e))?;
    // the http-kernel's request argument, as http-foundation's object
    let request = argument(2);
    let request = as_request(&request).map_or(request, RequestObject::value);
    form.handle_request(&request).map_err(|e| form_error(&e))?;
    let view = form.create_view(None).map_err(|e| form_error(&e))?;

    let mut context = PhpArray::new();
    context.insert("form", view_object(&view));
    let html = call(
        &argument(1),
        "render",
        &[Value::from("form.html.twig"), Value::Array(context)],
    )?;
    drop(view);
    let html: PhpString = html.to_php_string().unwrap_or_default();
    let response = Response::new(Some(html), 200, ResponseHeaderBag::empty())
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// The kernel class with its `testForm` controller method.
fn kernel_class() -> Class {
    let unbound = Controller::new(move |_| {
        Err(throwable(Thrown::new(
            "Error",
            format!("Non-static method {KERNEL_CLASS}::testForm() cannot be called statically"),
            0,
        )))
    })
    .with_name(format!("{KERNEL_CLASS}::testForm"))
    .with_parameters(vec![
        Parameter::new("formFactory").typed("Symfony\\Component\\Form\\FormFactoryInterface"),
        Parameter::new("twig").typed("Twig\\Environment"),
        Parameter::new("request").typed("Symfony\\Component\\HttpFoundation\\Request"),
    ]);
    Class::new(KERNEL_CLASS).with_method(
        Method::new("testForm", unbound).with_this(|_, arguments| test_form(arguments)),
    )
}

/// Declares the controllers' classes on this thread.
pub fn declare() {
    let mut classes = ClassRegistry::new();
    classes.declare_class(kernel_class()).expect("kernel class");
    for class in declare_controller_classes() {
        classes.declare_class(class).expect("controller class");
    }
    program::declare(Program::new(classes, Registry::default()));
}
