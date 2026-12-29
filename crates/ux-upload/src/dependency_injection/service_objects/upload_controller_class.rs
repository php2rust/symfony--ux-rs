//! The class `UploadController` with its actions, for the http-kernel
//! program.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Handle, Thrown, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{
    Controller, ControllerResult, Parameter, REQUEST_CLASS, as_request,
};
use symfony_http_kernel::controller_resolver::{Class, Method};
use symfony_http_kernel::exception::Throwable;

use super::service_of;
use crate::controller::UploadController;
use crate::controller::upload_controller::CLASS;
use crate::exception::Result;

type Action = fn(&UploadController, &Handle<Request>, &str) -> Result<Response>;

const ACTIONS: [(&str, Action); 5] = [
    ("init", |controller, request, _| controller.init(request)),
    ("direct", |controller, request, _| {
        controller.direct(request)
    }),
    ("resume", |controller, request, _| {
        controller.resume(request)
    }),
    ("handle", UploadController::handle),
    ("remove", |controller, request, _| {
        controller.remove(request)
    }),
];

/// `UploadController` with its actions.
#[must_use]
pub fn declare_controller_class() -> Class {
    ACTIONS
        .into_iter()
        .fold(Class::new(CLASS), |class, (name, action)| {
            class.with_method(method(name, action))
        })
}

fn error(class: &str, message: String) -> Throwable {
    Arc::new(Thrown::new(class, message, 0))
}

fn method(name: &'static str, action: Action) -> Method {
    let mut parameters = vec![Parameter::new("request").typed(REQUEST_CLASS)];
    if name == "handle" {
        parameters.push(Parameter::new("uploadId").typed("string"));
    }
    let unbound = Controller::new(move |_| {
        Err(error(
            "Error",
            format!("Non-static method {CLASS}::{name}() cannot be called statically"),
        ))
    })
    .with_name(format!("{CLASS}::{name}"))
    .with_parameters(parameters);
    Method::new(name, unbound).with_this(move |this, arguments| {
        let controller = service_of::<UploadController>(this).ok_or_else(|| {
            error(
                "Error",
                format!("Call to undefined method {}::{name}()", this.debug_type()),
            )
        })?;
        let request = arguments.first().cloned().unwrap_or_default();
        let request = as_request(&request).ok_or_else(|| {
            error(
                "TypeError",
                format!(
                    "{CLASS}::{name}(): Argument #1 ($request) must be of type {REQUEST_CLASS}, {} given",
                    request.debug_type()
                ),
            )
        })?;
        let upload_id = arguments
            .get(1)
            .and_then(Value::to_php_string)
            .unwrap_or_default();
        let response = action(&controller, &request, &upload_id.to_string_lossy())
            .map_err(|error| Arc::new(error) as Throwable)?;
        Ok(ControllerResult::Response(Handle::new(response)))
    })
}
