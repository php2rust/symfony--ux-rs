//! Port of `Symfony\UX\LiveComponent\EventListener\LiveComponentSubscriber`.
//!
//! It routes a live component request to the component's action, hydrates
//! the component from the request's props, and renders it into the
//! response (or a download, a removal, a redirect without content).
//!
//! Upstream's service locator (`ComponentRenderer`, `ComponentFactory`,
//! `LiveComponentHydrator`, `LiveComponentMetadataFactory`) is a
//! [`LiveComponentContainer`]: those services are bound to the thread that
//! renders, and an event listener is shared between threads. A download
//! from a `\Closure` writes its content with
//! `symfony_http_foundation::streamed_response::echo` (PHP's `echo` while the response
//! is sent).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/EventListener/LiveComponentSubscriber.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel shares exceptions and the container between threads (Arc), as PHP shares objects"
)]

use std::any::Any;
use std::fmt;
use std::fmt::Write as _;
use std::sync::Arc;

use php_value::json::decode_assoc;
use php_value::object::Closure;
use php_value::stream::{self as php_stream, Resource};
use php_value::{Handle, Key, Object, PhpArray, PhpString, Thrown, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::exception::{Class as FoundationClass, Error as FoundationError};
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks};
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::{
    ControllerEvent, ExceptionEvent, RequestEvent, ResponseEvent, ViewEvent,
};
use symfony_http_kernel::exception::{
    HttpArgs, HttpException, PhpClass, PhpException, Throwable, instance_of,
};
use symfony_http_kernel::http_kernel::KernelEvents;
use symfony_http_kernel::program;
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::mounted_component::{MountedComponent, MountedComponentHandle};

use crate::attribute::as_live_component::AsLiveComponent;
use crate::attribute::live_arg::LiveArg;
use crate::exception::http_exception;
use crate::live_response::{CLASS as LIVE_RESPONSE, Content, LiveResponse};
use crate::metadata::live_component_metadata_factory::live_component_class;

/// The class.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\EventListener\\LiveComponentSubscriber";

/// `InterceptChildComponentRenderSubscriber::CHILDREN_FINGERPRINTS_METADATA_KEY`.
pub const CHILDREN_FINGERPRINTS_METADATA_KEY: &str = "children_fingerprints";

const HTML_CONTENT_TYPE: &str = "application/vnd.live-component+html";
const REDIRECT_HEADER: &str = "X-Live-Redirect";
const HTML_LENGTH_HEADER: &str = "X-Live-Html-Length";
const DOWNLOAD_FILENAME_HEADER: &str = "X-Live-Download-Filename";
const DOWNLOAD_TYPE_HEADER: &str = "X-Live-Download-Type";
const DOWNLOAD_URL_HEADER: &str = "X-Live-Download-Url";
const REMOVE_HEADER: &str = "X-Live-Remove";

/// `MethodNotAllowedHttpException` and the other exceptions of
/// `symfony/http-kernel`, as the event dispatcher carries them.
type HttpResult<T> = Result<T, Throwable>;

/// The services upstream reads from its service locator
/// (`getSubscribedServices()`), for the thread that handles the request.
pub trait LiveComponentContainer: Send + Sync {
    /// `ComponentFactory::metadataFor($name)`: `\InvalidArgumentException`
    /// for an unknown component.
    ///
    /// # Errors
    ///
    /// What the component factory throws.
    fn metadata_for(&self, name: &str) -> Result<ComponentMetadata, Thrown>;

    /// `ComponentFactory::get($name)`: a new component object.
    ///
    /// # Errors
    ///
    /// What the component factory throws.
    fn get(&self, name: &str) -> Result<Object, Thrown>;

    /// `ComponentRenderer::render($mounted)`.
    ///
    /// # Errors
    ///
    /// What the renderer, the component and the template throw.
    fn render(&self, mounted: &MountedComponentHandle) -> Result<Vec<u8>, Thrown>;

    /// `LiveComponentHydrator::hydrate($component, $props, $updated,
    /// LiveComponentMetadataFactory::getMetadata($name),
    /// $propsFromParent)`.
    ///
    /// # Errors
    ///
    /// What the hydrator throws.
    fn hydrate(
        &self,
        component: &Object,
        props: PhpArray,
        updated: &PhpArray,
        name: &str,
        props_from_parent: PhpArray,
    ) -> Result<ComponentAttributes, Thrown>;
}

/// `class LiveComponentSubscriber`.
pub struct LiveComponentSubscriber {
    container: Arc<dyn LiveComponentContainer>,
    test_mode: bool,
}

impl fmt::Debug for LiveComponentSubscriber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveComponentSubscriber")
            .field("test_mode", &self.test_mode)
            .finish_non_exhaustive()
    }
}

/// A thrown PHP exception, as the kernel carries it (an HTTP exception
/// as one, so that it keeps its status code).
fn throwable(thrown: Thrown) -> Throwable {
    match http_exception(&thrown) {
        Some(http) => Arc::new(http),
        None => Arc::new(thrown),
    }
}

/// A `\RuntimeException` or another exception of PHP.
fn php(class: PhpClass, message: impl Into<PhpString>) -> Throwable {
    Arc::new(PhpException::new(class, message))
}

/// An http-foundation error.
fn foundation(error: FoundationError) -> Throwable {
    Arc::new(error)
}

/// `$request->attributes->get($key, $default)`.
fn attribute(request: &RequestHandle, key: &str, default: Value) -> Value {
    request.with(|r| r.attributes().get(key, default))
}

/// `$request->attributes->has($key)`.
fn has_attribute(request: &RequestHandle, key: &str) -> bool {
    request.with(|r| r.attributes().has(key))
}

/// `$request->attributes->set($key, $value)`.
fn set_attribute(request: &RequestHandle, key: &str, value: Value) {
    request.with_mut(|r| r.attributes_mut().set(key, value));
}

/// `$request->isMethod($method)`.
fn is_method(request: &RequestHandle, method: &str) -> HttpResult<bool> {
    request
        .with_mut(|r| r.is_method(method))
        .map_err(foundation)
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `$array[$key] ?? []` as an array.
fn array_entry(array: &PhpArray, key: &str) -> PhpArray {
    match array.get(&Key::from(key)) {
        Some(Value::Array(entry)) => entry.clone(),
        _ => PhpArray::new(),
    }
}

/// `$data[$key]` as argument `position` (`array $name`) of
/// `LiveComponentHydrator::hydrate()`: the browser can send any JSON
/// value.
fn hydrate_argument(data: &PhpArray, key: &str, position: u8, name: &str) -> HttpResult<PhpArray> {
    match data.get(&Key::from(key)) {
        Some(Value::Array(argument)) => Ok(argument.clone()),
        other => Err(php(
            PhpClass::TypeError,
            format!(
                "Symfony\\UX\\LiveComponent\\LiveComponentHydrator::hydrate(): Argument #{position} (${name}) must be of type array, {} given",
                other.map_or_else(|| "null".to_owned(), Value::debug_type)
            ),
        )),
    }
}

/// The `MountedComponent` of the `_mounted_component` attribute.
fn mounted_of(value: &Value) -> Option<MountedComponentHandle> {
    match value {
        Value::Object(object) => {
            let any: Arc<dyn Any + Send + Sync> = object.clone();
            any.downcast::<MountedComponent>().ok()
        }
        _ => None,
    }
}

/// A `MountedComponent` as a request attribute.
fn mounted_value(mounted: &MountedComponentHandle) -> Value {
    let object: Object = mounted.clone();
    Value::Object(object)
}

/// `new Response($content, 200, $headers)`.
fn response(content: Vec<u8>, headers: Vec<(&str, String)>) -> HttpResult<ResponseHandle> {
    let headers = ResponseHeaderBag::new(
        headers
            .into_iter()
            .map(|(key, value)| (key, HeaderValues::from(value.as_str()))),
    )
    .map_err(foundation)?;
    Response::new(Some(PhpString::from(content)), 200, headers)
        .map(Handle::new)
        .map_err(foundation)
}

impl LiveComponentSubscriber {
    /// `new LiveComponentSubscriber($container, $testMode)`.
    #[must_use]
    pub fn new(container: Arc<dyn LiveComponentContainer>, test_mode: bool) -> Self {
        Self {
            container,
            test_mode,
        }
    }

    /// `getSubscribedServices()`.
    #[must_use]
    pub const fn get_subscribed_services() -> [&'static str; 4] {
        [
            "Symfony\\UX\\TwigComponent\\ComponentRenderer",
            "Symfony\\UX\\TwigComponent\\ComponentFactory",
            "Symfony\\UX\\LiveComponent\\LiveComponentHydrator",
            "Symfony\\UX\\LiveComponent\\Metadata\\LiveComponentMetadataFactory",
        ]
    }

    /// `getSubscribedEvents()`.
    #[must_use]
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                KernelEvents::REQUEST,
                Subscription::Method("onKernelRequest"),
            ),
            // positive priority in case other ControllerEvent listeners
            // need the attributes we set
            (
                KernelEvents::CONTROLLER,
                Subscription::Prioritized("onKernelController", 10),
            ),
            (KernelEvents::VIEW, Subscription::Method("onKernelView")),
            (
                KernelEvents::RESPONSE,
                Subscription::Method("onKernelResponse"),
            ),
            // priority so that the exception is processed before it can be
            // logged as an error
            (
                KernelEvents::EXCEPTION,
                Subscription::Prioritized("onKernelException", 20),
            ),
        ]
    }

    /// `onKernelRequest($event)`.
    ///
    /// # Errors
    ///
    /// `NotFoundHttpException` for an unknown component or one that is
    /// not live, `MethodNotAllowedHttpException` for an action that is not
    /// a POST, and what decoding the request data and hydrating throw.
    pub fn on_kernel_request(&self, event: &RequestEvent) -> HttpResult<()> {
        let request = event.get_request().clone();

        if !self.is_live_component_request(&request)? {
            return Ok(());
        }

        if has_attribute(&request, "_controller") {
            return Ok(());
        }

        // the default "action" is get, which does nothing
        let action = text(&attribute(&request, "_live_action", Value::from("get")));
        let component_name = text(&attribute(&request, "_live_component", Value::Null));

        set_attribute(
            &request,
            "_component_name",
            Value::from(component_name.as_str()),
        );

        let metadata = match self.container.metadata_for(&component_name) {
            Ok(metadata) => metadata,
            Err(e) if e.class.eq_ignore_ascii_case("InvalidArgumentException") => {
                return Err(Arc::new(HttpException::not_found(HttpArgs {
                    previous: Some(throwable(e)),
                    ..HttpArgs::message(format!("Component \"{component_name}\" not found."))
                })));
            }
            Err(e) => return Err(throwable(e)),
        };

        if !metadata.get("live", Value::Bool(false)).is_truthy() {
            let class = metadata
                .class()
                .map_err(|e| php(PhpClass::Error, e.message()))?;
            return Err(Arc::new(HttpException::not_found(HttpArgs::message(
                format!(
                    "\"{}\" ({component_name}) is not a Live Component.",
                    class.to_string_lossy()
                ),
            ))));
        }

        let service_id = || -> HttpResult<String> {
            metadata
                .service_id()
                .map(|id| id.to_string_lossy().into_owned())
                .map_err(|e| php(PhpClass::Error, e.message()))
        };

        if action == "get" {
            let default_action = text(&metadata.get("default_action", Value::from("__invoke")));
            let default_action = default_action.trim_matches(|c| c == '(' || c == ')');

            // set default controller for "default" action
            set_attribute(
                &request,
                "_controller",
                Value::from(format!("{}::{default_action}", service_id()?).as_str()),
            );
            set_attribute(&request, "_component_default_action", Value::Bool(true));

            return Ok(());
        }

        if !is_method(&request, "post")? {
            return Err(Arc::new(HttpException::method_not_allowed(
                ["POST"],
                HttpArgs::default(),
            )));
        }

        if action == "_batch" {
            // use batch controller
            let data = Self::parse_data_for(&request)?;

            set_attribute(
                &request,
                "_controller",
                Value::from("ux.live_component.batch_action_controller"),
            );
            set_attribute(&request, "serviceId", Value::from(service_id()?.as_str()));
            set_attribute(
                &request,
                "actions",
                data.get(&Key::from("actions")).cloned().unwrap_or_default(),
            );
            let component = self.container.get(&component_name).map_err(throwable)?;
            let mounted = self.hydrate_component(&component, &component_name, &request)?;
            set_attribute(&request, "_mounted_component", mounted_value(&mounted));
            set_attribute(&request, "_is_live_batch_action", Value::Bool(true));

            return Ok(());
        }

        set_attribute(
            &request,
            "_controller",
            Value::from(format!("{}::{action}", service_id()?).as_str()),
        );
        Ok(())
    }

    /// `onKernelController($event)`.
    ///
    /// # Errors
    ///
    /// `\RuntimeException` for a controller that is not
    /// `[$component, $action]`, `NotFoundHttpException` for an action
    /// that is not allowed, `MethodNotAllowedHttpException` for a GET of
    /// a POST-only component, and what hydrating throws.
    pub fn on_kernel_controller(&self, event: &ControllerEvent) -> HttpResult<()> {
        let request = event.get_request();

        if !self.is_live_component_request(&request)? {
            return Ok(());
        }

        if attribute(&request, "_is_live_batch_action", Value::Null).is_truthy() {
            return Ok(());
        }

        let not_valid = || php(PhpClass::RuntimeException, "Not a valid live component.");
        let controller = event.get_controller();
        let Some(Value::Array(callable)) = controller.callable() else {
            return Err(not_valid());
        };
        if callable.len() != 2 {
            return Err(not_valid());
        }
        let (Some(Value::Object(component)), Some(action)) = (
            callable.get(&Key::Int(0)).cloned(),
            callable.get(&Key::Int(1)).map(text),
        ) else {
            return Err(not_valid());
        };
        let mut component = component;

        let class = live_component_class(component.class());
        if !attribute(&request, "_component_default_action", Value::Bool(false)).is_truthy()
            && !class
                .as_ref()
                .is_some_and(|class| AsLiveComponent::is_action_allowed(class, &action))
        {
            return Err(Arc::new(HttpException::not_found(HttpArgs::message(
                format!(
                    "The action \"{action}\" either doesn't exist or is not allowed in \"{}\". Make sure it exist and has the LiveAction attribute above it.",
                    component.class()
                ),
            ))));
        }

        let component_name = match attribute(&request, "_component_name", Value::Null) {
            Value::Null => mounted_of(&attribute(&request, "_mounted_component", Value::Null))
                .map_or_else(String::new, |mounted| {
                    String::from_utf8_lossy(mounted.name()).into_owned()
                }),
            name => text(&name),
        };
        let request_method = match self.container.metadata_for(&component_name) {
            Ok(metadata) => match metadata.get("method", Value::Null) {
                Value::Null => "post".to_owned(),
                method => text(&method),
            },
            Err(e) => return Err(throwable(e)),
        };

        // $requestMethod 'post' allows POST requests only
        // $requestMethod 'get' allows GET and POST requests.
        if is_method(&request, "get")? && request_method == "post" {
            return Err(Arc::new(HttpException::method_not_allowed(
                [request_method.to_ascii_uppercase()],
                HttpArgs::default(),
            )));
        }

        // Either we:
        //      A) We do NOT have a _mounted_component, so hydrate $component
        //          (normal situation, rendering a single component)
        //      B) We DO have a _mounted_component, so no need to hydrate,
        //          but we DO need to make sure it's set as the controller.
        //          (sub-request during batch controller)
        if has_attribute(&request, "_mounted_component") {
            // override the component with our already-mounted version
            if let Some(mounted) =
                mounted_of(&attribute(&request, "_mounted_component", Value::Null))
            {
                component = mounted.component().clone();
                let mut pair = PhpArray::new();
                // a new list always has its next index free
                let _ = pair.push(Value::Object(component.clone()));
                let _ = pair.push(Value::from(action.as_str()));
                let registry = program::current().classes;
                let controller = registry
                    .controller(&Value::Array(pair))
                    .ok_or_else(not_valid)?;
                event.set_controller(controller, None);
            }
        } else {
            let name = text(&attribute(&request, "_component_name", Value::Null));
            let mounted = self.hydrate_component(&component, &name, &request)?;
            set_attribute(&request, "_mounted_component", mounted_value(&mounted));
        }

        // read the action arguments from the request, unless they're
        // already set (batch sub-requests)
        let action_arguments = match attribute(&request, "_component_action_args", Value::Null) {
            Value::Array(arguments) if has_attribute(&request, "_component_action_args") => {
                arguments
            }
            _ if has_attribute(&request, "_component_action_args") => PhpArray::new(),
            _ => array_entry(&Self::parse_data_for(&request)?, "args"),
        };
        // extra variables to be made available to the controller
        // (for "actions" only)
        if let Some(class) = live_component_class(component.class()) {
            for (parameter, arg) in LiveArg::live_args(&class, &action) {
                if let Some(value) = action_arguments.get(&Key::from(arg.as_str()))
                    && !value.is_null()
                {
                    set_attribute(&request, &parameter, value.clone());
                }
            }
        }
        Ok(())
    }

    /// `parseDataFor($request)`: the live request data (`props`,
    /// `updated`, `args`, `actions`, `children`, `propsFromParent`), read
    /// once from the query string (a GET) or the `data` body field.
    fn parse_data_for(request: &RequestHandle) -> HttpResult<PhpArray> {
        if !has_attribute(request, "_live_request_data") {
            let has_props = request.with(|r| r.query().has("props"));
            let live_request_data = if has_props {
                let mut data = PhpArray::new();
                data.insert(
                    "props",
                    Value::Array(Self::parse_json_from_query(request, "props")?),
                );
                data.insert(
                    "updated",
                    Value::Array(Self::parse_json_from_query(request, "updated")?),
                );
                data.insert("args", Value::Array(PhpArray::new()));
                data.insert("actions", Value::Array(PhpArray::new()));
                data.insert(
                    "children",
                    Value::Array(Self::parse_json_from_query(request, "children")?),
                );
                data.insert(
                    "propsFromParent",
                    Value::Array(Self::parse_json_from_query(request, "propsFromParent")?),
                );
                data
            } else {
                let body = request
                    .with(|r| r.request().get("data", Value::Null))
                    .map_err(foundation)?;
                let request_data = match decode_assoc(
                    body.to_php_string().unwrap_or_default().as_bytes(),
                    512,
                    true,
                ) {
                    Ok(Value::Array(data)) => data,
                    Ok(_) => PhpArray::new(),
                    Err(e) => {
                        return Err(foundation(FoundationError::with_previous(
                            FoundationClass::Json,
                            "Could not decode request body.",
                            e.code(),
                            FoundationError::new(FoundationClass::PhpJson, e.message()),
                        )));
                    }
                };
                let mut data = PhpArray::new();
                for key in [
                    "props",
                    "updated",
                    "args",
                    "actions",
                    "children",
                    "propsFromParent",
                ] {
                    data.insert(
                        key,
                        request_data
                            .get(&Key::from(key))
                            .filter(|value| !value.is_null())
                            .cloned()
                            .unwrap_or_else(|| Value::Array(PhpArray::new())),
                    );
                }
                data
            };

            set_attribute(
                request,
                "_live_request_data",
                Value::Array(live_request_data),
            );
        }

        match attribute(request, "_live_request_data", Value::Null) {
            Value::Array(data) => Ok(data),
            _ => Ok(PhpArray::new()),
        }
    }

    /// `onKernelView($event)`.
    ///
    /// # Errors
    ///
    /// Upstream's `\LogicException`s for a `LiveResponse` from a GET or
    /// from the default action, and what rendering throws.
    pub fn on_kernel_view(&self, event: &mut ViewEvent) -> HttpResult<()> {
        let request = event.get_request().clone();
        if !self.is_live_component_request(&request)? {
            return Ok(());
        }

        let controller_result = event.get_controller_result().clone();
        let live_response = match &controller_result {
            Value::Object(object) if object.class() == LIVE_RESPONSE => {
                object.downcast_ref::<LiveResponse>().cloned()
            }
            _ => None,
        };

        if !event.is_main_request() {
            // sub-request (batch): the render happens later, so hand the
            // directive up
            if live_response.is_some() {
                set_attribute(&request, "_live_response", controller_result);
            }
            event.set_response(response(Vec::new(), Vec::new())?);

            return Ok(());
        }

        if live_response.is_some() {
            Self::assert_live_response_is_allowed(&request)?;
        }

        let mounted = mounted_of(&attribute(&request, "_mounted_component", Value::Null))
            .ok_or_else(|| {
                php(
                    PhpClass::Error,
                    "Call to a member function getComponent() on null",
                )
            })?;
        if !attribute(&request, "_component_default_action", Value::Bool(false)).is_truthy() {
            // On custom action, props may be updated by the server side
            let mut live_request_data = match attribute(&request, "_live_request_data", Value::Null)
            {
                Value::Array(data) => data,
                _ => PhpArray::new(),
            };
            live_request_data.insert(
                "responseProps",
                Value::Array(mounted.component().properties()),
            );
            set_attribute(
                &request,
                "_live_request_data",
                Value::Array(live_request_data),
            );
        }

        event.set_response(self.create_response(&mounted, live_response.as_ref())?);
        Ok(())
    }

    /// `assertLiveResponseIsAllowed($request)`: a download answers a user
    /// intent, so it is restricted to what can only come from one.
    fn assert_live_response_is_allowed(request: &RequestHandle) -> HttpResult<()> {
        if !is_method(request, "post")? {
            return Err(php(
                PhpClass::LogicException,
                "A LiveResponse can only be returned from a POST request. A GET is replayable (prefetch, crawlers), which downloading a file or removing a component is not.",
            ));
        }

        if attribute(request, "_component_default_action", Value::Bool(false)).is_truthy() {
            return Err(php(
                PhpClass::LogicException,
                "A LiveResponse cannot be returned from the default action: it runs on every re-render, so a polling component would trigger it over and over. Return it from a LiveAction or a LiveListener instead.",
            ));
        }
        Ok(())
    }

    /// `onKernelException($event)`: an `UnprocessableEntityHttpException`
    /// re-renders the mounted component.
    ///
    /// # Errors
    ///
    /// What rendering throws.
    pub fn on_kernel_exception(&self, event: &mut ExceptionEvent) -> HttpResult<()> {
        let request = event.get_request().clone();
        if !self.is_live_component_request(&request)? {
            return Ok(());
        }

        if !instance_of(
            &**event.get_throwable(),
            "Symfony\\Component\\HttpKernel\\Exception\\UnprocessableEntityHttpException",
        ) {
            return Ok(());
        }

        // in case the exception was too early somehow
        let Some(mounted) = mounted_of(&attribute(&request, "_mounted_component", Value::Null))
        else {
            return Ok(());
        };

        event.set_response(self.create_response(&mounted, None)?);
        Ok(())
    }

    /// `onKernelResponse($event)`: a redirect becomes a `204` with
    /// `X-Live-Redirect` and the redirect's headers.
    ///
    /// # Errors
    ///
    /// What reading the request's `Accept` header and copying the headers
    /// throw.
    pub fn on_kernel_response(&self, event: &mut ResponseEvent) -> HttpResult<()> {
        let request = event.get_request().clone();
        let original = event.get_response().clone();

        if !event.is_main_request() {
            return Ok(());
        }

        if !self.is_live_component_request(&request)? {
            return Ok(());
        }

        if !original.with(Response::is_redirection) {
            return Ok(());
        }

        if self.test_mode && !Self::accepts_html(&request)? {
            // Make testing redirections easier
            return Ok(());
        }

        let headers = ResponseHeaderBag::new([(REDIRECT_HEADER, HeaderValues::from("1"))])
            .map_err(foundation)?;
        let mut no_content = Response::new(None::<PhpString>, Response::HTTP_NO_CONTENT, headers)
            .map_err(foundation)?;
        let all: Vec<(Vec<u8>, HeaderValues)> = original.with(|r| {
            r.headers()
                .all()
                .iter()
                .map(|(key, values)| (key.bytes().to_vec(), HeaderValues::Many(values.clone())))
                .collect()
        });
        no_content.headers_mut().add(all).map_err(foundation)?;

        event.set_response(Handle::new(no_content));
        Ok(())
    }

    /// `createResponse($mounted, $liveResponse)`.
    fn create_response(
        &self,
        mounted: &MountedComponentHandle,
        live_response: Option<&LiveResponse>,
    ) -> HttpResult<ResponseHandle> {
        let component = mounted.component().clone();

        if let Some(class) = live_component_class(component.class()) {
            for method in AsLiveComponent::pre_re_render_methods(&class) {
                component
                    .call_method(&method.name, &[])
                    .unwrap_or(Ok(Value::Null))
                    .map_err(throwable)?;
            }
        }

        let html = self.container.render(mounted).map_err(throwable)?;

        let Some(live_response) = live_response else {
            return response(html, vec![("Content-Type", HTML_CONTENT_TYPE.to_owned())]);
        };

        if live_response.is_remove() {
            // the render carries the usual LiveComponent instructions,
            // including emitted events; the browser processes them before
            // taking the component off the page
            return response(
                html,
                vec![
                    ("Content-Type", HTML_CONTENT_TYPE.to_owned()),
                    (REMOVE_HEADER, "1".to_owned()),
                ],
            );
        }

        if let Some(url) = &live_response.url {
            // the render is untouched; the browser fetches the file itself
            return response(
                html,
                vec![
                    ("Content-Type", HTML_CONTENT_TYPE.to_owned()),
                    (DOWNLOAD_URL_HEADER, url.clone()),
                ],
            );
        }

        // the file rides along in the same body, right after the HTML: the
        // component still re-renders, so anything the action changed
        // survives the download
        let html_length = html.len();
        let mut headers = vec![
            ("Content-Type", HTML_CONTENT_TYPE.to_owned()),
            (HTML_LENGTH_HEADER, html_length.to_string()),
            // headers are ASCII only, so the real name is percent-encoded
            (
                DOWNLOAD_FILENAME_HEADER,
                rawurlencode(live_response.filename.as_deref().unwrap_or_default()),
            ),
            (
                DOWNLOAD_TYPE_HEADER,
                live_response.content_type.clone().unwrap_or_default(),
            ),
        ];

        // knowing both lengths lets the browser report progress over the
        // whole body
        if let Some(size) = live_response.size {
            let total = i64::try_from(html_length)
                .unwrap_or(i64::MAX)
                .saturating_add(size);
            headers.push(("Content-Length", total.to_string()));
        }

        let content = live_response.content.clone();
        if let Some(Content::String(content)) = &content {
            let mut body = html;
            body.extend_from_slice(content.as_bytes());
            return response(body, headers);
        }

        let bag = ResponseHeaderBag::new(
            headers
                .into_iter()
                .map(|(key, value)| (key, HeaderValues::from(value.as_str()))),
        )
        .map_err(foundation)?;
        let callback: streamed_response::Callback = Arc::new(move || {
            streamed_response::echo(html.clone());
            match &content {
                Some(Content::Closure(closure)) => echo_closure(closure),
                Some(Content::File(file)) => {
                    echo_stream(php_stream::fopen(file.get_pathname(), b"r").ok().flatten())
                }
                Some(Content::Resource(resource)) => echo_stream(Some(resource.clone())),
                _ => Ok(()),
            }
        });
        streamed_response::new(CallbackOrChunks::Callback(callback), 200, bag)
            .map(Handle::new)
            .map_err(foundation)
    }

    /// `isLiveComponentRequest($request)`: the `_live_component` attribute
    /// and, outside test mode, `X-Requested-With: XMLHttpRequest` (a
    /// header that is not CORS-safelisted, so a cross-origin request needs
    /// a preflight) and the live component `Accept` type.
    ///
    /// # Errors
    ///
    /// What reading the `Accept` header throws.
    pub fn is_live_component_request(&self, request: &RequestHandle) -> HttpResult<bool> {
        if !has_attribute(request, "_live_component") {
            return Ok(false);
        }

        if self.test_mode {
            return Ok(true);
        }

        // Require a non-CORS-safelisted request header to force a
        // preflight on cross-origin requests (which Symfony does not answer
        // for LiveComponent endpoints), preventing CSRF. The Accept header
        // alone is insufficient because it is CORS-safelisted (Fetch spec
        // §3.2.2) and can be set cross-origin without a preflight.
        let requested_with = request.with(|r| r.headers().get("X-Requested-With", None));
        if requested_with.as_ref().map(PhpString::as_bytes) != Some(b"XMLHttpRequest".as_slice()) {
            return Ok(false);
        }

        Self::accepts_html(request)
    }

    /// `in_array(self::HTML_CONTENT_TYPE, $request->getAcceptableContentTypes(), true)`.
    fn accepts_html(request: &RequestHandle) -> HttpResult<bool> {
        let types = request
            .with_mut(Request::get_acceptable_content_types)
            .map_err(foundation)?;
        Ok(types
            .iter()
            .any(|ty| ty.as_bytes() == HTML_CONTENT_TYPE.as_bytes()))
    }

    /// `hydrateComponent($component, $componentName, $request)`.
    fn hydrate_component(
        &self,
        component: &Object,
        component_name: &str,
        request: &RequestHandle,
    ) -> HttpResult<MountedComponentHandle> {
        let data = Self::parse_data_for(request)?;
        let props = hydrate_argument(&data, "props", 2, "props")?;
        let updated = hydrate_argument(&data, "updated", 3, "updatedProps")?;
        let from_parent = hydrate_argument(&data, "propsFromParent", 5, "updatedPropsFromParent")?;
        let component_attributes = self
            .container
            .hydrate(component, props, &updated, component_name, from_parent)
            .map_err(throwable)?;

        let mounted = Arc::new(MountedComponent::new(
            component_name,
            component.clone(),
            Arc::new(component_attributes),
            Some(PhpArray::new()),
            PhpArray::new(),
        ));

        mounted
            .add_extra_metadata(
                CHILDREN_FINGERPRINTS_METADATA_KEY.as_bytes(),
                data.get(&Key::from("children"))
                    .cloned()
                    .unwrap_or_default(),
            )
            .map_err(|e| php(PhpClass::Error, e.message()))?;

        Ok(mounted)
    }

    /// `parseJsonFromQuery($request, $key)`.
    fn parse_json_from_query(request: &RequestHandle, key: &str) -> HttpResult<PhpArray> {
        if !request.with(|r| r.query().has(key)) {
            return Ok(PhpArray::new());
        }

        let json = request
            .with(|r| r.query().get(key, Value::Null))
            .map_err(foundation)?;
        match decode_assoc(
            json.to_php_string().unwrap_or_default().as_bytes(),
            512,
            false,
        ) {
            Ok(Value::Array(array)) => Ok(array),
            // json_decode(): array return type
            Ok(other) => Err(php(
                PhpClass::TypeError,
                format!(
                    "{CLASS}::parseJsonFromQuery(): Return value must be of type array, {} returned",
                    other.debug_type()
                ),
            )),
            Err(e) => Err(foundation(FoundationError::with_previous(
                FoundationClass::Json,
                format!("Invalid JSON on query string \"{key}\"."),
                0,
                FoundationError::new(FoundationClass::PhpJson, e.message()),
            ))),
        }
    }
}

/// `$result = $content(); foreach ($result as $chunk) echo $chunk;` (a
/// closure may echo directly, or return an iterable to be streamed).
fn echo_closure(closure: &Closure) -> Result<(), streamed_response::Throwable> {
    let result = closure
        .call(&[])
        .map_err(|e| -> streamed_response::Throwable { Arc::new(e) })?;
    if let Value::Array(chunks) = result {
        for (_, chunk) in chunks.iter() {
            streamed_response::echo(chunk.to_php_string().unwrap_or_default());
        }
    }
    Ok(())
}

/// `while (!feof($content)) echo fread($content, 8192);`.
fn echo_stream(stream: Option<Resource>) -> Result<(), streamed_response::Throwable> {
    let Some(stream) = stream else {
        return Ok(());
    };
    while !php_stream::feof(&stream).map_err(|e| -> streamed_response::Throwable { Arc::new(e) })? {
        let chunk = php_stream::fread(&stream, 8192)
            .map_err(|e| -> streamed_response::Throwable { Arc::new(e) })?
            .unwrap_or_default();
        streamed_response::echo(chunk);
    }
    Ok(())
}

/// `rawurlencode($string)`.
fn rawurlencode(string: &str) -> String {
    let mut encoded = String::new();
    for byte in string.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

impl EventSubscriber for LiveComponentSubscriber {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}

impl Callable for LiveComponentSubscriber {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        let boxed = |e: Throwable| -> symfony_event_dispatcher::Throwable { Box::new(e) };
        let given = event.class();
        let type_error = |class: &str| {
            boxed(php(
                PhpClass::TypeError,
                format!(
                    "{CLASS}::{method}(): Argument #1 ($event) must be of type {class}, {given} given"
                ),
            ))
        };
        match method {
            "onKernelRequest" => event.downcast_mut::<RequestEvent>().map_or_else(
                || Err(type_error(RequestEvent::CLASS)),
                |event| self.on_kernel_request(event).map_err(boxed),
            ),
            "onKernelController" => event.downcast_mut::<ControllerEvent>().map_or_else(
                || Err(type_error(ControllerEvent::CLASS)),
                |event| self.on_kernel_controller(event).map_err(boxed),
            ),
            "onKernelView" => event.downcast_mut::<ViewEvent>().map_or_else(
                || Err(type_error(ViewEvent::CLASS)),
                |event| self.on_kernel_view(event).map_err(boxed),
            ),
            "onKernelResponse" => event.downcast_mut::<ResponseEvent>().map_or_else(
                || Err(type_error(ResponseEvent::CLASS)),
                |event| self.on_kernel_response(event).map_err(boxed),
            ),
            "onKernelException" => event.downcast_mut::<ExceptionEvent>().map_or_else(
                || Err(type_error(ExceptionEvent::CLASS)),
                |event| self.on_kernel_exception(event).map_err(boxed),
            ),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}
