//! The bundle's services as PHP objects, and their constructors.
//!
//! A container made by symfony-rs's `ContainerBuilder` holds PHP values.
//! [`register_classes`] declares the classes the bundle's definitions
//! name, with the constructors of the services a kernel creates: the
//! Turbo Frame helper, the identifier accessor, the Twig extension and
//! runtime, the Mercure renderers and the request listener.
//!
//! The Twig environment is not `Send`: a renderer service keeps the
//! `twig` service value, and the runtime makes the Rust renderers with
//! the environment of the thread that renders.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects; twig shares its extensions and runtimes (Rc)"
)]

use std::rc::Rc;
use std::result::Result as StdResult;
use std::sync::Arc;

use mercure::hub_interface::SharedHub;
use mercure_bundle::service_objects::hub_of;
use php_value::value::Thrown;
use php_value::{PhpArray, PhpObject, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_property_access::dependency_injection::PropertyAccessorObject;
use symfony_stimulus_bundle::dependency_injection::service_objects::stimulus_helper_of;
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use symfony_twig_bridge::service::{EnvironmentObject, ExtensionObject, RuntimeObject};
use twig::extension::Extension;
use twig::runtime_loader::Runtime;

use crate::bridge::mercure::mercure_stream_source_renderer::MercureStreamSourceRenderer;
use crate::bridge::mercure::turbo_stream_listen_renderer::TurboStreamListenRenderer;
use crate::broadcaster::id_accessor::{IdAccessor, SharedPropertyAccessor};
use crate::broadcaster::twig_broadcaster::twig_exception;
use crate::classes::{
    BROADCAST_LISTENER, BROADCASTER_INTERFACE, ID_ACCESSOR, IMUX_BROADCASTER, MERCURE_BROADCASTER,
    MERCURE_STREAM_SOURCE_RENDERER, REQUEST_LISTENER, TURBO_STREAM_LISTEN_RENDERER,
    TWIG_BROADCASTER,
};
use crate::error::{Error, Result};
use crate::locator::{Factory, Locator};
use crate::request::request_listener::RequestListener;
use crate::stream_source_renderer_interface::{
    CLASS as STREAM_SOURCE_RENDERER_INTERFACE, StreamSourceRendererInterface,
};
use crate::turbo_frame::TurboFrame;
use crate::twig::turbo_runtime::{CLASS as TURBO_RUNTIME, TurboRuntime};
use crate::twig::turbo_stream_listen_renderer_interface::{
    CLASS as TURBO_STREAM_LISTEN_RENDERER_INTERFACE, TurboStreamListenRendererInterface,
};
use crate::twig::twig_extension::{CLASS as TWIG_EXTENSION, TwigExtension};

/// `RequestStack::class`.
const REQUEST_STACK: &str = "Symfony\\Component\\HttpFoundation\\RequestStack";
/// `HubInterface::class`.
const HUB_INTERFACE: &str = "Symfony\\Component\\Mercure\\HubInterface";
/// `StimulusHelper::class`.
const STIMULUS_HELPER: &str = "Symfony\\UX\\StimulusBundle\\Helper\\StimulusHelper";
/// `Environment::class`.
const ENVIRONMENT: &str = "Twig\\Environment";
/// `PropertyAccessorInterface::class`.
const PROPERTY_ACCESSOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface";
/// `ContainerInterface::class` of PSR-11.
const PSR_CONTAINER: &str = "Psr\\Container\\ContainerInterface";

/// The `TypeError` of argument `position` (1-based) of `class`'s
/// constructor.
fn type_error(class: &str, position: usize, name: &str, types: &str, value: &Value) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{position} (${name}) must be of type {types}, {} given",
            value.debug_type()
        ),
    )
}

/// Argument `index` (0-based); `null` when it was not passed.
fn argument(arguments: &PhpArray, index: usize) -> Value {
    arguments.values().nth(index).cloned().unwrap_or_default()
}

// ----- TurboFrame -----

/// The `turbo.frame` service.
#[derive(Debug, Clone)]
pub struct TurboFrameObject(pub TurboFrame);

/// The Turbo Frame helper a PHP value holds.
#[must_use]
pub fn turbo_frame_of(value: &Value) -> Option<TurboFrame> {
    value
        .as_object()?
        .downcast_ref::<TurboFrameObject>()
        .map(|object| object.0.clone())
}

impl PhpObject for TurboFrameObject {
    fn class(&self) -> &str {
        TurboFrame::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["isFrameRequest".to_owned(), "getRequestId".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<StdResult<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "isframerequest" => Some(Ok(Value::Bool(self.0.is_frame_request()))),
            "getrequestid" => Some(Ok(self
                .0
                .get_request_id()
                .map_or(Value::Null, Value::String))),
            _ => None,
        }
    }
}

/// `new TurboFrame($requestStack)`.
fn new_turbo_frame(arguments: &PhpArray) -> DiResult<Value> {
    let value = argument(arguments, 0);
    let request_stack = RequestStackObject::stack(&value)
        .ok_or_else(|| type_error(TurboFrame::CLASS, 1, "requestStack", REQUEST_STACK, &value))?;
    Ok(Value::new_object(TurboFrameObject(TurboFrame::new(
        request_stack,
    ))))
}

// ----- IdAccessor -----

/// The `turbo.id_accessor` service.
#[derive(Debug, Clone)]
pub struct IdAccessorObject(pub IdAccessor);

/// The identifier accessor a PHP value holds.
#[must_use]
pub fn id_accessor_of(value: &Value) -> Option<IdAccessor> {
    value
        .as_object()?
        .downcast_ref::<IdAccessorObject>()
        .map(|object| object.0.clone())
}

impl PhpObject for IdAccessorObject {
    fn class(&self) -> &str {
        ID_ACCESSOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `new IdAccessor($propertyAccessor, $doctrine)`: the Doctrine registry
/// is not a service here (no `DoctrineBundle`), so it must be `null`.
fn new_id_accessor(arguments: &PhpArray) -> DiResult<Value> {
    let value = argument(arguments, 0);
    let property_accessor = if value.is_null() {
        None
    } else {
        let accessor = PropertyAccessorObject::of(&value).ok_or_else(|| {
            type_error(
                ID_ACCESSOR,
                1,
                "propertyAccessor",
                &format!("?{PROPERTY_ACCESSOR_INTERFACE}"),
                &value,
            )
        })?;
        Some(accessor as SharedPropertyAccessor)
    };
    let doctrine = argument(arguments, 1);
    if !doctrine.is_null() {
        return Err(type_error(
            ID_ACCESSOR,
            2,
            "doctrine",
            "?Doctrine\\Persistence\\ManagerRegistry",
            &doctrine,
        ));
    }
    Ok(Value::new_object(IdAccessorObject(IdAccessor::new(
        property_accessor,
    ))))
}

/// An `IdAccessor` argument.
fn id_accessor_argument(class: &str, position: usize, value: &Value) -> DiResult<IdAccessor> {
    id_accessor_of(value)
        .ok_or_else(|| type_error(class, position, "idAccessor", ID_ACCESSOR, value))
}

/// A `HubInterface` argument.
fn hub_argument(class: &str, position: usize, value: &Value) -> DiResult<SharedHub> {
    hub_of(value).ok_or_else(|| type_error(class, position, "hub", HUB_INTERFACE, value))
}

/// The `twig` service's environment on this thread.
fn environment(twig: &Value) -> Result<Rc<twig::Environment>> {
    let object = EnvironmentObject::of(twig).ok_or_else(|| {
        Error::new(
            "TypeError",
            format!(
                "The \"twig\" service is not a {ENVIRONMENT}, {} given.",
                twig.debug_type()
            ),
        )
    })?;
    object.environment().map_err(|e| twig_exception(&e))
}

// ----- the Mercure renderers -----

/// A `turbo.mercure.<hub>.stream_source_renderer` service.
#[derive(Debug, Clone)]
pub struct StreamSourceRendererObject {
    id_accessor: IdAccessor,
    twig: Value,
    hub_name: String,
    hub: Option<SharedHub>,
    ignore_cookie_domain_errors: bool,
    logger: Value,
}

impl StreamSourceRendererObject {
    /// The renderer, on the environment of this thread.
    ///
    /// # Errors
    ///
    /// The environment's errors.
    pub fn renderer(&self) -> Result<MercureStreamSourceRenderer> {
        Ok(MercureStreamSourceRenderer::new(
            self.id_accessor.clone(),
            environment(&self.twig)?,
            self.hub_name.clone(),
            self.hub.clone(),
            self.ignore_cookie_domain_errors,
            logger_of(&self.logger),
        ))
    }
}

impl PhpObject for StreamSourceRendererObject {
    fn class(&self) -> &str {
        MERCURE_STREAM_SOURCE_RENDERER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            MERCURE_STREAM_SOURCE_RENDERER,
            STREAM_SOURCE_RENDERER_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }
}

/// `new MercureStreamSourceRenderer($idAccessor, $twig, $hubName, $hub,
/// $ignoreCookieDomainErrors, $logger)`.
fn new_mercure_stream_source_renderer(arguments: &PhpArray) -> DiResult<Value> {
    let class = MERCURE_STREAM_SOURCE_RENDERER;
    let id_accessor = id_accessor_argument(class, 1, &argument(arguments, 0))?;
    let twig = argument(arguments, 1);
    if EnvironmentObject::of(&twig).is_none() {
        return Err(type_error(class, 2, "twig", ENVIRONMENT, &twig));
    }
    let hub_name = match argument(arguments, 2) {
        Value::String(name) => name.to_string_lossy().into_owned(),
        other => return Err(type_error(class, 3, "hubName", "string", &other)),
    };
    let hub = match argument(arguments, 3) {
        Value::Null => None,
        value => Some(hub_argument(class, 4, &value)?),
    };
    Ok(Value::new_object(StreamSourceRendererObject {
        id_accessor,
        twig,
        hub_name,
        hub,
        ignore_cookie_domain_errors: argument(arguments, 4).is_truthy(),
        logger: argument(arguments, 5),
    }))
}

/// A `turbo.mercure.<hub>.renderer` service.
#[derive(Debug, Clone)]
pub struct ListenRendererObject(TurboStreamListenRenderer);

impl PhpObject for ListenRendererObject {
    fn class(&self) -> &str {
        TURBO_STREAM_LISTEN_RENDERER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            TURBO_STREAM_LISTEN_RENDERER,
            TURBO_STREAM_LISTEN_RENDERER_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }
}

/// `new TurboStreamListenRenderer($hub, $stimulusHelper, $idAccessor,
/// $twig, $hubName)`.
fn new_turbo_stream_listen_renderer(arguments: &PhpArray) -> DiResult<Value> {
    let class = TURBO_STREAM_LISTEN_RENDERER;
    let hub = hub_argument(class, 1, &argument(arguments, 0))?;
    let helper = argument(arguments, 1);
    let stimulus_helper: StimulusHelper = stimulus_helper_of(&helper)
        .ok_or_else(|| type_error(class, 2, "stimulusHelper", STIMULUS_HELPER, &helper))?;
    let id_accessor = id_accessor_argument(class, 3, &argument(arguments, 2))?;
    let twig = argument(arguments, 3);
    if EnvironmentObject::of(&twig).is_none() {
        return Err(type_error(class, 4, "twig", ENVIRONMENT, &twig));
    }
    let hub_name = match argument(arguments, 4) {
        Value::Null => None,
        Value::String(name) => Some(name.to_string_lossy().into_owned()),
        other => return Err(type_error(class, 5, "hubName", "?string", &other)),
    };
    Ok(Value::new_object(ListenRendererObject(
        TurboStreamListenRenderer::new(hub, stimulus_helper, id_accessor, hub_name),
    )))
}

// ----- the Twig extension and runtime -----

/// The services of a `tagged_locator` argument, as a [`Locator`] of
/// renderers made by `make`.
fn locator<T: ?Sized + 'static>(value: &Value, make: fn(&Value) -> Result<Rc<T>>) -> Locator<T> {
    let Some(service_locator) = value.as_object().and_then(|object| {
        object
            .downcast_ref::<ServiceLocator>()
            .map(|_| Arc::clone(object))
    }) else {
        return Locator::default();
    };
    let Some(locator) = service_locator.downcast_ref::<ServiceLocator>() else {
        return Locator::default();
    };
    let factories = locator
        .get_provided_services()
        .into_iter()
        .map(|(id, _)| {
            let service_locator = Arc::clone(&service_locator);
            let service_id = id.clone();
            let factory: Factory<T> = Rc::new(move || {
                let Some(locator) = service_locator.downcast_ref::<ServiceLocator>() else {
                    return Err(Error::new("Error", "The locator is not a service locator."));
                };
                let service = locator
                    .get(&service_id)
                    .map_err(|e| Error::new(e.class(), e.to_string()))?;
                make(&service)
            });
            (id, factory)
        })
        .collect();
    Locator::new(factories)
}

/// A located `TurboStreamListenRendererInterface` service.
fn listen_renderer(value: &Value) -> Result<Rc<dyn TurboStreamListenRendererInterface>> {
    let renderer = value
        .as_object()
        .and_then(|object| object.downcast_ref::<ListenRendererObject>())
        .ok_or_else(|| {
            Error::new(
                "TypeError",
                format!(
                    "The renderer must implement {TURBO_STREAM_LISTEN_RENDERER_INTERFACE}, {} given.",
                    value.debug_type()
                ),
            )
        })?;
    Ok(Rc::new(renderer.0.clone()))
}

/// A located `StreamSourceRendererInterface` service.
fn stream_source_renderer(value: &Value) -> Result<Rc<dyn StreamSourceRendererInterface>> {
    let renderer = value
        .as_object()
        .and_then(|object| object.downcast_ref::<StreamSourceRendererObject>())
        .ok_or_else(|| {
            Error::new(
                "TypeError",
                format!(
                    "The renderer must implement {STREAM_SOURCE_RENDERER_INTERFACE}, {} given.",
                    value.debug_type()
                ),
            )
        })?;
    Ok(Rc::new(renderer.renderer()?))
}

/// `new TurboRuntime($turboStreamListenRenderers, $defaultTransport,
/// $turboFrame, $streamSourceRenderers)`.
fn new_turbo_runtime(arguments: &PhpArray) -> DiResult<Value> {
    let listen_renderers = argument(arguments, 0);
    let default_transport = match argument(arguments, 1) {
        Value::String(transport) => transport.to_string_lossy().into_owned(),
        other => {
            return Err(type_error(
                TURBO_RUNTIME,
                2,
                "defaultTransport",
                "string",
                &other,
            ));
        }
    };
    let frame = argument(arguments, 2);
    let turbo_frame = turbo_frame_of(&frame)
        .ok_or_else(|| type_error(TURBO_RUNTIME, 3, "turboFrame", TurboFrame::CLASS, &frame))?;
    let stream_source_renderers = argument(arguments, 3);
    for (position, value) in [(1, &listen_renderers), (4, &stream_source_renderers)] {
        let is_locator = value
            .as_object()
            .is_some_and(|object| object.downcast_ref::<ServiceLocator>().is_some());
        if !value.is_null() && !is_locator {
            return Err(type_error(
                TURBO_RUNTIME,
                position,
                "renderers",
                PSR_CONTAINER,
                value,
            ));
        }
    }
    Ok(RuntimeObject::value(TURBO_RUNTIME, move || {
        let runtime: Runtime = Rc::new(TurboRuntime::new(
            locator(&listen_renderers, listen_renderer),
            default_transport.clone(),
            turbo_frame.clone(),
            locator(&stream_source_renderers, stream_source_renderer),
        ));
        Ok(runtime)
    }))
}

/// `new TwigExtension()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a class constructor"
)]
fn new_twig_extension(_arguments: &PhpArray) -> DiResult<Value> {
    Ok(ExtensionObject::value(TWIG_EXTENSION, || {
        let extension: Rc<dyn Extension> = Rc::new(TwigExtension);
        Ok(extension)
    }))
}

/// `new RequestListener()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a class constructor"
)]
fn new_request_listener(_arguments: &PhpArray) -> DiResult<Value> {
    Ok(CallableObject::new(Arc::new(RequestListener)).into_value())
}

/// A class constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Declares to `registry` the classes and interfaces of the bundle's
/// services, with the constructors of those a kernel creates.
pub fn register_classes(registry: &mut ClassRegistry) {
    for interface in [
        BROADCASTER_INTERFACE,
        STREAM_SOURCE_RENDERER_INTERFACE,
        TURBO_STREAM_LISTEN_RENDERER_INTERFACE,
    ] {
        registry.add_class(ClassMetadata::interface(interface));
    }

    let reflected: [(&str, &[&str]); 4] = [
        (IMUX_BROADCASTER, &[BROADCASTER_INTERFACE]),
        (TWIG_BROADCASTER, &[BROADCASTER_INTERFACE]),
        (MERCURE_BROADCASTER, &[BROADCASTER_INTERFACE]),
        (BROADCAST_LISTENER, &[]),
    ];
    for (class, interfaces) in reflected {
        registry.add_class(ClassMetadata::class(class).with_interfaces(interfaces));
    }

    let constructors: [(&str, &[&str], Constructor); 6] = [
        (TurboFrame::CLASS, &[], new_turbo_frame),
        (ID_ACCESSOR, &[], new_id_accessor),
        (
            MERCURE_STREAM_SOURCE_RENDERER,
            &[STREAM_SOURCE_RENDERER_INTERFACE],
            new_mercure_stream_source_renderer,
        ),
        (
            TURBO_STREAM_LISTEN_RENDERER,
            &[TURBO_STREAM_LISTEN_RENDERER_INTERFACE],
            new_turbo_stream_listen_renderer,
        ),
        (TWIG_EXTENSION, &[], new_twig_extension),
        (TURBO_RUNTIME, &[], new_turbo_runtime),
    ];
    for (class, interfaces, constructor) in constructors {
        registry.add_class(
            ClassMetadata::class(class)
                .with_interfaces(interfaces)
                .with_constructor(constructor),
        );
    }
    registry.add_class(
        ClassMetadata::class(REQUEST_LISTENER)
            .with_method(MethodMetadata::public("__invoke"))
            .with_constructor(new_request_listener),
    );
}
