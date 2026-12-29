//! The controller `kernel::profile`, with the controller of the bundle, as
//! the http-kernel program of the thread that handles the requests.
//!
//! Upstream: symfony/ux-upload tests/Fixtures/Kernel.php

use std::sync::Arc;

use php_value::constants::Registry;
use php_value::{Handle, PhpArray, PhpString, Thrown, Value, php_array};
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::exception::Error as FormError;
use symfony_form::form_view::view_object;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::program::{self, Program};
use symfony_twig_bridge::service::{EnvironmentObject, thrown};
use symfony_ux_upload::dependency_injection::service_objects::declare_controller_class;
use symfony_ux_upload::upload::UploadedFile;

use crate::fixtures::profile_type;
use crate::helpers::{contents, hash, json_encode};
use crate::test_kernel::KERNEL_CLASS;

fn form_error(error: &FormError) -> Throwable {
    Arc::new(error.to_thrown())
}

fn response(
    content: Vec<u8>,
    status: i64,
    content_type: &str,
) -> Result<ControllerResult, Throwable> {
    let headers = ResponseHeaderBag::new([("Content-Type", content_type)])
        .map_err(|error| Arc::new(error) as Throwable)?;
    let response = Response::new(Some(PhpString::from(content)), status, headers)
        .map_err(|error| Arc::new(error) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// `profile(Request $request, FormFactoryInterface $formFactory,
/// Environment $twig)`.
fn profile(arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let [request, form_factory, twig] = arguments else {
        panic!("profile() has three arguments");
    };
    let request = as_request(request).map_or_else(|| request.clone(), RequestObject::value);
    let form_factory = form_factory_of(form_factory).expect("a form factory");
    let twig = EnvironmentObject::of(twig).expect("a Twig environment");

    let form = form_factory
        .create_named("profile", profile_type::CLASS, Value::Null, PhpArray::new())
        .map_err(|error| form_error(&error))?;
    form.handle_request(&request)
        .map_err(|error| form_error(&error))?;
    let data = |name: &str| form.get(name).and_then(|field| field.get_data());

    if form.is_submitted() && form.is_valid().map_err(|error| form_error(&error))? {
        let document = data("document").map_err(|error| form_error(&error))?;
        let document = UploadedFile::of(&document).expect("an uploaded file");
        let content = contents(&document.open_stream().expect("a stream"));
        let body = json_encode(php_array! {
            "age" => data("age").map_err(|error| form_error(&error))?,
            "filename" => document.get_client_original_name().clone(),
            "size" => document.get_size(),
            "sha256" => hash("sha256", &content),
        });
        return response(body.into_bytes(), 200, "application/json");
    }

    let view = form.create_view(None).map_err(|error| form_error(&error))?;
    let html = twig
        .render(
            b"profile.html.twig",
            php_array! { "form" => view_object(&view) },
        )
        .map_err(|error| Arc::new(thrown(&error)) as Throwable)?;
    let status = if form.is_submitted() { 422 } else { 200 };
    response(html, status, "text/html; charset=UTF-8")
}

fn kernel_class() -> Class {
    let unbound = Controller::new(move |_| {
        let message =
            format!("Non-static method {KERNEL_CLASS}::profile() cannot be called statically");
        Err(Arc::new(Thrown::new("Error", message, 0)) as Throwable)
    })
    .with_name(format!("{KERNEL_CLASS}::profile"))
    .with_parameters(vec![
        Parameter::new("request").typed("Symfony\\Component\\HttpFoundation\\Request"),
        Parameter::new("formFactory").typed("Symfony\\Component\\Form\\FormFactoryInterface"),
        Parameter::new("twig").typed("Twig\\Environment"),
    ]);
    let method = Method::new("profile", unbound).with_this(|_, arguments| profile(arguments));
    Class::new(KERNEL_CLASS).with_method(method)
}

/// Declares the classes of the controllers on this thread.
pub fn declare() {
    let mut classes = ClassRegistry::new();
    for class in [kernel_class(), declare_controller_class()] {
        classes.declare_class(class).expect("a controller class");
    }
    program::declare(Program::new(classes, Registry::default()));
}
