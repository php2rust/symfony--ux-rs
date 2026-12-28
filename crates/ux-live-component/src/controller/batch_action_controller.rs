//! Port of `Symfony\UX\LiveComponent\Controller\BatchActionController`.
//!
//! The controller of a `_batch` live request: each action runs as a
//! sub-request on the already-mounted component. [`declare_class`] gives
//! the class with its `__invoke()` method, for the http-kernel program
//! that resolves controllers.
//!
//! Upstream: symfony/ux-live-component src/Controller/BatchActionController.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel and the http-kernel throwables are shared (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_value::{Handle, Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_http_foundation::request::{Duplicate, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::{
    Controller, ControllerResult, Parameter, REQUEST_CLASS, as_request,
};
use symfony_http_kernel::controller_resolver::{Class, Method};
use symfony_http_kernel::exception::{HttpArgs, HttpException, Throwable};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::HttpKernelObject;

use crate::live_response::LiveResponse;

/// `Symfony\UX\LiveComponent\Controller\BatchActionController`.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\Controller\\BatchActionController";

/// `Symfony\UX\TwigComponent\MountedComponent`.
const MOUNTED_COMPONENT: &str = "Symfony\\UX\\TwigComponent\\MountedComponent";

/// `final class BatchActionController`.
#[derive(Clone)]
pub struct BatchActionController {
    kernel: Arc<dyn HttpKernelInterface>,
}

impl BatchActionController {
    /// Must match `MAX_ACTIONS_PER_BATCH` on the JS side
    /// (`assets/src/Component/index.ts`).
    pub const MAX_ACTIONS_PER_BATCH: usize = 50;

    /// `__construct(HttpKernelInterface $kernel)`.
    pub fn new(kernel: Arc<dyn HttpKernelInterface>) -> Self {
        Self { kernel }
    }

    /// `__invoke($request, $_mounted_component, $serviceId, $actions)`:
    /// the first response of an action that is not rendered (its own, or a
    /// listener's), else the last `LiveResponse` of an action (or `null`),
    /// for `kernel.view` to render the component. The render is only skipped
    /// when every action asks for it.
    ///
    /// # Errors
    ///
    /// `BadRequestHttpException` for no actions, too many actions or an
    /// action without a name, and what a sub-request throws.
    pub fn invoke(
        &self,
        request: &RequestHandle,
        mounted_component: &Value,
        service_id: &PhpString,
        actions: &PhpArray,
    ) -> Result<ControllerResult, Throwable> {
        // controller attributes of the component, like #[IsGranted], are only checked
        // by the sub-request of each action
        if actions.is_empty() {
            return Err(bad_request("No actions in batch."));
        }

        if actions.len() > Self::MAX_ACTIONS_PER_BATCH {
            return Err(bad_request("Too many actions in batch."));
        }

        // sub-requests are not rendered, so a directive returned by one of
        // them has to be carried up to the final render. The last one wins.
        // The render is only skipped when every action asks for it, otherwise the
        // skip is ignored.
        let mut live_response = Value::Null;
        let route_attributes = request.with(|r| {
            let route_params = r
                .attributes()
                .get("_route_params", Value::Array(PhpArray::new()));
            let mut attributes = match &route_params {
                Value::Array(params) => params.clone(),
                _ => PhpArray::new(),
            };
            attributes.insert("_route", r.attributes().get("_route", Value::Null));
            attributes.insert("_route_params", route_params);
            attributes
        });
        let mut no_render_response = Value::Null;
        let mut every_action_returns_no_render = true;

        for (_, action) in actions.iter() {
            let entry = |key: &str| match action {
                Value::Array(action) => action.get(&Key::from(key)).filter(|v| !v.is_null()),
                _ => None,
            };
            let Some(name) = entry("name").cloned() else {
                return Err(bad_request("Invalid JSON."));
            };

            let mut controller = PhpArray::new();
            controller.insert(0, Value::String(service_id.clone()));
            controller.insert(1, name);
            let mut attributes = route_attributes.clone();
            attributes.insert("_controller", Value::Array(controller));
            attributes.insert(
                "_component_action_args",
                entry("args")
                    .cloned()
                    .unwrap_or_else(|| Value::Array(PhpArray::new())),
            );
            attributes.insert("_mounted_component", mounted_component.clone());
            attributes.insert("_live_component", Value::String(service_id.clone()));

            let sub_request = request
                .with_mut(|r: &mut Request| {
                    r.duplicate(Duplicate {
                        attributes: Some(attributes),
                        ..Duplicate::default()
                    })
                })
                .map_err(|e| Arc::new(e) as Throwable)?;
            let sub_request = Handle::new(sub_request);

            let response =
                self.kernel
                    .handle(&sub_request, <dyn HttpKernelInterface>::SUB_REQUEST, false)?;

            let (is_rendered, action_response) = sub_request.with(|r| {
                let attributes = r.attributes();
                (
                    attributes.has("_live_response"),
                    attributes.get("_live_response", Value::Null),
                )
            });

            if action_response
                .as_object()
                .and_then(|response| response.downcast_ref::<LiveResponse>())
                .is_some_and(LiveResponse::is_no_render)
            {
                no_render_response = action_response;
            } else {
                every_action_returns_no_render = false;
                if !action_response.is_null() {
                    live_response = action_response;
                }
            }

            // the action returned a response, or a listener answered instead of it,
            // like a denied access
            if !is_rendered {
                return Ok(ControllerResult::Response(response));
            }
        }

        Ok(ControllerResult::Value(if every_action_returns_no_render {
            no_render_response
        } else {
            live_response
        }))
    }
}

impl fmt::Debug for BatchActionController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BatchActionController")
            .finish_non_exhaustive()
    }
}

/// `new BadRequestHttpException($message)`.
fn bad_request(message: &str) -> Throwable {
    Arc::new(HttpException::bad_request(HttpArgs::message(message)))
}

/// The controller as the container's service.
#[derive(Clone, Debug)]
pub struct BatchActionControllerObject(pub BatchActionController);

impl BatchActionControllerObject {
    /// The service of the controller with `kernel`, the `http_kernel`
    /// service.
    pub fn value(kernel: &Value) -> Option<Value> {
        let kernel = HttpKernelObject::from_value(kernel)?;
        Some(Value::new_object(Self(BatchActionController::new(
            kernel.http_kernel().clone(),
        ))))
    }
}

impl PhpObject for BatchActionControllerObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `new \TypeError(...)` for an argument of the wrong type.
fn type_error(position: usize, name: &str, expected: &str, value: &Value) -> Throwable {
    Arc::new(Thrown::new(
        "TypeError",
        format!(
            "{CLASS}::__invoke(): Argument #{position} (${name}) must be of type {expected}, {} given",
            value.debug_type()
        ),
        0,
    ))
}

/// The class with its `__invoke()` method, for the http-kernel program.
pub fn declare_class() -> Class {
    let unbound = Controller::new(|_| {
        Err(Arc::new(Thrown::new(
            "Error",
            format!("Non-static method {CLASS}::__invoke() cannot be called statically"),
            0,
        )) as Throwable)
    })
    .with_name(format!("{CLASS}::__invoke"))
    .with_parameters(vec![
        Parameter::new("request").typed(REQUEST_CLASS),
        Parameter::new("_mounted_component").typed(MOUNTED_COMPONENT),
        Parameter::new("serviceId").typed("string"),
        Parameter::new("actions").typed("array"),
    ]);
    Class::new(CLASS).with_method(
        Method::new("__invoke", unbound).with_this(|this, arguments| {
            let argument = |at: usize| arguments.get(at).cloned().unwrap_or(Value::Null);
            let controller = this
                .as_object()
                .and_then(|o| o.downcast_ref::<BatchActionControllerObject>())
                .map(|object| object.0.clone())
                .ok_or_else(|| type_error(0, "this", CLASS, this))?;
            let request = as_request(&argument(0))
                .ok_or_else(|| type_error(1, "request", REQUEST_CLASS, &argument(0)))?;
            let mounted = argument(1);
            if !mounted
                .as_object()
                .is_some_and(|o| o.class() == MOUNTED_COMPONENT || o.instance_of(MOUNTED_COMPONENT))
            {
                return Err(type_error(
                    2,
                    "_mounted_component",
                    MOUNTED_COMPONENT,
                    &mounted,
                ));
            }
            let Value::String(service_id) = argument(2) else {
                return Err(type_error(3, "serviceId", "string", &argument(2)));
            };
            let Value::Array(actions) = argument(3) else {
                return Err(type_error(4, "actions", "array", &argument(3)));
            };
            controller.invoke(&request, &mounted, &service_id, &actions)
        }),
    )
}
