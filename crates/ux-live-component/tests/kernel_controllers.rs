//! The test kernel's controllers (`kernel::index`,
//! `kernel::renderTemplate`, `kernel::renderNamespacedTemplate`), as the
//! http-kernel program of the thread that handles the requests.
//!
//! Upstream: symfony/ux-live-component tests/Fixtures/Kernel.php

#![expect(
    clippy::disallowed_types,
    reason = "http-kernel throwables are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::constants::Registry;
use php_value::{Handle, PhpString, Thrown, Value};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::program::{self, Program};

use crate::test_kernel::KERNEL_CLASS;

/// `FilesystemLoader::MAIN_NAMESPACE`.
const MAIN_NAMESPACE: &str = "__main__";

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

/// The kernel class with its controller methods.
fn kernel_class() -> Class {
    Class::new(KERNEL_CLASS)
        .with_method(method("index", Vec::new(), |_, _| response("index")))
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

/// Declares the program of this thread: the kernel's controllers.
pub fn declare() {
    let mut classes = ClassRegistry::new();
    classes.declare_class(kernel_class()).expect("kernel class");
    program::declare(Program::new(classes, Registry::default()));
}
