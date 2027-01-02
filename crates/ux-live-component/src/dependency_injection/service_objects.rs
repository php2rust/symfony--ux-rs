//! The constructors of the bundle's run-time services.
//!
//! A booted container calls them. The services fall into three groups:
//!
//! - Shared services, which hold no Twig state: the
//!   `DeterministicTwigIdCalculator`, the `FingerprintCalculator`, the
//!   `TwigAttributeHelperFactory`, the `LiveResponder`, the
//!   `TemplateMap`, the `LiveComponentStack` (over twig-component's shared
//!   stack) and the `TemplateCacheWarmer`.
//! - Services that render with Twig, which is bound to one thread: the
//!   metadata factory, the hydrator, the attributes creator, the child
//!   component partial renderer and the request props extractor. Each is
//!   a [`LiveService`] that keeps its constructor arguments; the first
//!   call on a thread builds the service for that thread, and later calls
//!   on the thread get the same object, as PHP shares the service.
//! - The event subscribers, as event-dispatcher `CallableObject`s, and
//!   the Twig extension and runtime, as twig-bridge `ExtensionObject` and
//!   `RuntimeObject`. A subscriber that reads services from a service
//!   locator gets a [`LiveServiceLocator`] over that locator.
//!
//! symfony-rs has no constructor for the `type_info.resolver`
//! (`TypeResolver`) service yet, and has one for `property_info`
//! (`PropertyInfoExtractor`) only in the framework bundle's run-time
//! classes; [`register_property_info_classes`] gives the ones the
//! metadata factory needs that the registry lacks.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig shares its extensions, runtimes and the services of its thread (Rc); services are shared (Arc)"
)]

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use php_value::{Handle, Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_cache::dependency_injection::pool_of;
use symfony_console::ConsoleError;
use symfony_console::application::SharedCommand;
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::EventSubscriber;
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_form::dependency_injection::services::form_type_value;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_property_access::PropertyAccessor;
use symfony_property_access::dependency_injection::PropertyAccessorObject;
use symfony_property_info::dependency_injection::extractor_objects::{
    PropertyInfoExtractorObject, PropertyInfoService,
};
use symfony_property_info::dependency_injection::reflection_extractor_object::ReflectionExtractorObject;
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_property_info::{
    Context, PropertyAccessExtractor, PropertyDescriptionExtractor, PropertyInfoExtractor,
    PropertyInitializableExtractor, PropertyListExtractor, PropertyTypeExtractor,
};
use symfony_security_csrf::values::{
    CSRF_TOKEN_MANAGER_INTERFACE, token_manager_of, token_manager_value,
};
use symfony_stimulus_bundle::dependency_injection::service_objects::stimulus_helper_of;
use symfony_twig_bridge::service::{EnvironmentObject, ExtensionObject, RuntimeObject};
use symfony_twig_bundle::bridge_services::ServiceUrlGenerator;
use symfony_type_info::type_resolver::TypeResolver;
use symfony_type_info::{Exception as TypeException, Type};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_factory::ComponentFactory;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::component_stack::ComponentStack;
use symfony_ux_twig_component::dependency_injection::service_objects::{
    component_factory_of, component_renderer_of, component_renderer_twig_of, component_stack_of,
};
use symfony_ux_twig_component::mounted_component::MountedComponentHandle;
use twig::extension::Extension;
use twig::interpreter::functions;
use twig::runtime::escaper::EscaperRuntime;
use twig::runtime_loader::Runtime;
use twig::{Error, named_functions};

use super::hydration_extensions::LazyHydrationExtensions;
use crate::command::live_component_debug_command::{
    self, LiveComponentDebugCommand, MetadataFactoryClosure,
};
use crate::component_validator::{self, ComponentValidator, ComponentValidatorObject};
use crate::controller::batch_action_controller::{self, BatchActionControllerObject};
use crate::event_listener::add_live_attributes_subscriber::AddLiveAttributesSubscriber;
use crate::event_listener::data_model_props_subscriber::DataModelPropsSubscriber;
use crate::event_listener::defer_live_component_subscriber::DeferLiveComponentSubscriber;
use crate::event_listener::intercept_child_component_render_subscriber::InterceptChildComponentRenderSubscriber;
use crate::event_listener::live_component_subscriber::{
    self, LiveComponentContainer, LiveComponentSubscriber,
};
use crate::event_listener::live_url_subscriber::{self, LiveUrlSubscriber};
use crate::event_listener::request_initialize_subscriber::RequestInitializeSubscriber;
use crate::form::live_request_csrf_token_manager::{self, LiveRequestCsrfTokenManager};
use crate::form::types::{LiveCollectionType, live_collection_type};
use crate::hydration::HydrationExtensionInterface;
use crate::live_component_hydrator::{LiveComponentHydrator, LiveSerializer};
use crate::live_responder::LiveResponder;
use crate::metadata::live_component_metadata_cache_warmer::LiveComponentMetadataCacheWarmer;
use crate::metadata::live_component_metadata_factory::{
    Error as MetadataError, LiveComponentMetadataFactory,
};
use crate::serializer::ComponentSerializer;
use crate::service_locator::LiveServiceLocator;
use crate::twig::deterministic_twig_id_calculator::DeterministicTwigIdCalculator;
use crate::twig::live_component_extension::{EXTENSION, LiveComponentExtension};
use crate::twig::live_component_runtime::{self, LiveComponentRuntime};
use crate::twig::template_cache_warmer::TemplateCacheWarmer;
use crate::twig::template_map::TemplateMap;
use crate::util::child_component_partial_renderer::ChildComponentPartialRenderer;
use crate::util::fingerprint_calculator::FingerprintCalculator;
use crate::util::live_component_stack::LiveComponentStack;
use crate::util::live_controller_attributes_creator::LiveControllerAttributesCreator;
use crate::util::request_props_extractor::RequestPropsExtractor;
use crate::util::twig_attribute_helper_factory::TwigAttributeHelperFactory;

/// `Symfony\UX\LiveComponent\Metadata\LiveComponentMetadataFactory`.
pub const METADATA_FACTORY: &str =
    "Symfony\\UX\\LiveComponent\\Metadata\\LiveComponentMetadataFactory";
/// `Symfony\UX\LiveComponent\LiveComponentHydrator`.
pub const HYDRATOR: &str = "Symfony\\UX\\LiveComponent\\LiveComponentHydrator";
/// `Symfony\UX\LiveComponent\Util\LiveControllerAttributesCreator`.
pub const ATTRIBUTES_CREATOR: &str =
    "Symfony\\UX\\LiveComponent\\Util\\LiveControllerAttributesCreator";
/// `Symfony\UX\LiveComponent\Util\ChildComponentPartialRenderer`.
pub const CHILD_COMPONENT_PARTIAL_RENDERER: &str =
    "Symfony\\UX\\LiveComponent\\Util\\ChildComponentPartialRenderer";
/// `Symfony\UX\LiveComponent\Util\RequestPropsExtractor`.
pub const REQUEST_PROPS_EXTRACTOR: &str = "Symfony\\UX\\LiveComponent\\Util\\RequestPropsExtractor";
/// `Symfony\UX\LiveComponent\Twig\DeterministicTwigIdCalculator`.
pub const ID_CALCULATOR: &str = "Symfony\\UX\\LiveComponent\\Twig\\DeterministicTwigIdCalculator";
/// `Symfony\UX\LiveComponent\Util\FingerprintCalculator`.
pub const FINGERPRINT_CALCULATOR: &str = "Symfony\\UX\\LiveComponent\\Util\\FingerprintCalculator";
/// `Symfony\UX\LiveComponent\Util\TwigAttributeHelperFactory`.
pub const ATTRIBUTE_HELPER_FACTORY: &str =
    "Symfony\\UX\\LiveComponent\\Util\\TwigAttributeHelperFactory";
/// `Symfony\UX\LiveComponent\LiveResponder`.
pub const LIVE_RESPONDER: &str = "Symfony\\UX\\LiveComponent\\LiveResponder";
/// `Symfony\UX\LiveComponent\Util\LiveComponentStack`.
pub const LIVE_COMPONENT_STACK: &str = "Symfony\\UX\\LiveComponent\\Util\\LiveComponentStack";
/// `Symfony\UX\TwigComponent\ComponentFactory`, a key of the locators.
const COMPONENT_FACTORY: &str = "Symfony\\UX\\TwigComponent\\ComponentFactory";
/// `RouterInterface::class`.
const ROUTER_INTERFACE: &str = "Symfony\\Component\\Routing\\RouterInterface";
/// `ComponentRenderer::class`.
const COMPONENT_RENDERER: &str = "Symfony\\UX\\TwigComponent\\ComponentRenderer";
/// `Twig\Environment`, a key of the locators.
const TWIG_ENVIRONMENT: &str = "Twig\\Environment";

/// The event subscribers of the bundle.
const DATA_MODEL_PROPS_SUBSCRIBER: &str =
    "Symfony\\UX\\LiveComponent\\EventListener\\DataModelPropsSubscriber";
const INTERCEPT_CHILD_SUBSCRIBER: &str =
    "Symfony\\UX\\LiveComponent\\EventListener\\InterceptChildComponentRenderSubscriber";
const ADD_LIVE_ATTRIBUTES_SUBSCRIBER: &str =
    "Symfony\\UX\\LiveComponent\\EventListener\\AddLiveAttributesSubscriber";
const REQUEST_INITIALIZE_SUBSCRIBER: &str =
    "Symfony\\UX\\LiveComponent\\EventListener\\RequestInitializeSubscriber";
const DEFER_SUBSCRIBER: &str =
    "Symfony\\UX\\LiveComponent\\EventListener\\DeferLiveComponentSubscriber";

/// `Symfony\Component\PropertyInfo\PropertyInfoExtractor`.
pub const PROPERTY_INFO_EXTRACTOR: &str = "Symfony\\Component\\PropertyInfo\\PropertyInfoExtractor";
/// `Symfony\Component\TypeInfo\TypeResolver\TypeResolver`.
pub const TYPE_RESOLVER: &str = "Symfony\\Component\\TypeInfo\\TypeResolver\\TypeResolver";

/// A `TypeError` for a constructor argument of the wrong service.
fn type_error(class: &str, value: &Value) -> Error {
    Error::exception(
        "TypeError",
        format!(
            "A {class} service was expected, {} given.",
            value.debug_type()
        ),
    )
}

/// A Twig error as the container's error.
fn di_error(error: &Error) -> DiError {
    DiError::new(
        ErrorKind::Other(error.class().to_owned()),
        String::from_utf8_lossy(error.message()).into_owned(),
    )
}

/// A constructor argument, by position.
fn argument(arguments: &PhpArray, position: i64) -> Value {
    arguments
        .get(&Key::Int(position))
        .cloned()
        .unwrap_or_default()
}

/// `(string) $value`.
fn text(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .unwrap_or_default()
        .as_bytes()
        .to_vec()
}

/// `$object->$method(...$arguments)` on a service.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Error> {
    let Value::Object(object) = object else {
        return Err(Error::exception(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                object.debug_type()
            ),
        ));
    };
    object
        .call_method(method, arguments)
        .unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                PhpString::from(format!(
                    "Call to undefined method {}::{method}()",
                    object.class()
                )),
                0,
            ))
        })
        .map_err(Error::from)
}

/// The escaper of the `twig` service: its charset.
fn escaper(twig: &Value) -> Result<EscaperRuntime, Error> {
    let charset = call(twig, "getCharset", &[])?;
    Ok(EscaperRuntime::new(&text(&charset)))
}

/// The `property_accessor` service of an argument.
fn property_accessor(value: &Value) -> Result<Arc<PropertyAccessor>, Error> {
    PropertyAccessorObject::of(value).ok_or_else(|| type_error("PropertyAccessor", value))
}

/// A service of a service locator value (`$container->get($id)`).
fn locator_get(locator: &Value, id: &str) -> Result<Value, Error> {
    let Some(locator) = locator
        .as_object()
        .and_then(|object| object.downcast_ref::<ServiceLocator>())
    else {
        return Err(type_error("ServiceLocator", locator));
    };
    locator
        .get(id)
        .map_err(|e| Error::exception(e.class(), e.message()))
}

/// The identities of the [`LiveService`]s: each thread keeps its built
/// services by them.
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// The services this thread built, by [`LiveService`] id.
    static BUILT: RefCell<HashMap<u64, Rc<dyn Any>>> = RefCell::default();
}

/// A service that renders with Twig: the constructor arguments, from
/// which each thread builds the service once.
#[derive(Debug)]
pub struct LiveService {
    id: u64,
    class: &'static str,
    arguments: PhpArray,
}

impl LiveService {
    fn value(class: &'static str, arguments: &PhpArray) -> Value {
        Value::Object(Arc::new(Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            class,
            arguments: arguments.clone(),
        }))
    }

    /// The service of `value`, built on this thread by `build` the first
    /// time.
    fn built<T: 'static>(
        value: &Value,
        class: &'static str,
        build: fn(&PhpArray) -> Result<T, Error>,
    ) -> Result<Rc<T>, Error> {
        let service = value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .filter(|service| service.class == class)
            .ok_or_else(|| type_error(class, value))?;
        let cached = BUILT.with(|built| built.borrow().get(&service.id).cloned());
        if let Some(cached) = cached {
            return cached.downcast::<T>().map_err(|_| type_error(class, value));
        }
        // The build can build other services: no borrow while it runs.
        let object = Rc::new(build(&service.arguments)?);
        BUILT.with(|built| {
            built
                .borrow_mut()
                .insert(service.id, Rc::clone(&object) as Rc<dyn Any>);
        });
        Ok(object)
    }
}

impl PhpObject for LiveService {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        if self.class == METADATA_FACTORY {
            vec!["reset".to_owned()]
        } else {
            Vec::new()
        }
    }

    /// `reset()` of the metadata factory (`kernel.reset`): this thread
    /// builds it again.
    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if self.class != METADATA_FACTORY || !name.eq_ignore_ascii_case("reset") {
            return None;
        }
        BUILT.with(|built| built.borrow_mut().remove(&self.id));
        Some(Ok(Value::Null))
    }
}

/// The `ux.live_component.metadata_factory` service of the calling thread.
///
/// # Errors
///
/// When `value` is not that service, or building it fails.
pub fn metadata_factory_of(value: &Value) -> Result<Rc<LiveComponentMetadataFactory>, Error> {
    LiveService::built(value, METADATA_FACTORY, metadata_factory)
}

/// The `ux.live_component.live_responder` service: the responder that
/// every thread shares.
///
/// # Errors
///
/// When `value` is not that service.
pub fn live_responder_of(value: &Value) -> Result<Handle<LiveResponder>, Error> {
    value
        .as_object()
        .and_then(|object| object.downcast_ref::<LiveResponderObject>())
        .map(|responder| responder.0.clone())
        .ok_or_else(|| type_error(LIVE_RESPONDER, value))
}

/// The `ux.live_component.live_responder` service.
#[derive(Debug)]
struct LiveResponderObject(Handle<LiveResponder>);

impl PhpObject for LiveResponderObject {
    fn class(&self) -> &str {
        LIVE_RESPONDER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["reset".to_owned()]
    }

    /// `reset()` (`kernel.reset`).
    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("reset").then(|| {
            self.0.with_mut(LiveResponder::reset);
            Ok(Value::Null)
        })
    }
}

/// The `ux.live_component.component_hydrator` service of the calling
/// thread.
///
/// # Errors
///
/// When `value` is not that service, or building it fails.
pub fn hydrator_of(value: &Value) -> Result<Rc<LiveComponentHydrator>, Error> {
    LiveService::built(value, HYDRATOR, hydrator)
}

/// The `ux.live_component.live_controller_attributes_creator` service of
/// the calling thread.
///
/// # Errors
///
/// When `value` is not that service, or building it fails.
pub fn attributes_creator_of(value: &Value) -> Result<Rc<LiveControllerAttributesCreator>, Error> {
    LiveService::built(value, ATTRIBUTES_CREATOR, attributes_creator)
}

/// The `ux.live_component.child_component_partial_renderer` service of the
/// calling thread.
///
/// # Errors
///
/// When `value` is not that service, or building it fails.
pub fn child_component_partial_renderer_of(
    value: &Value,
) -> Result<Rc<ChildComponentPartialRenderer>, Error> {
    LiveService::built(
        value,
        CHILD_COMPONENT_PARTIAL_RENDERER,
        child_component_partial_renderer,
    )
}

/// The `ux.live_component.query_string_props_extractor` service of the
/// calling thread.
///
/// # Errors
///
/// When `value` is not that service, or building it fails.
pub fn request_props_extractor_of(value: &Value) -> Result<Rc<RequestPropsExtractor>, Error> {
    LiveService::built(value, REQUEST_PROPS_EXTRACTOR, request_props_extractor)
}

/// The `ux.live_component.deterministic_id_calculator` service.
#[derive(Debug)]
pub struct IdCalculatorObject(pub Arc<DeterministicTwigIdCalculator>);

impl PhpObject for IdCalculatorObject {
    fn class(&self) -> &str {
        ID_CALCULATOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["reset".to_owned()]
    }

    /// `reset()` (`kernel.reset`).
    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("reset").then(|| {
            self.0.reset();
            Ok(Value::Null)
        })
    }
}

/// The calculator of a `ux.live_component.deterministic_id_calculator`
/// service value.
///
/// # Errors
///
/// When `value` is not that service.
pub fn id_calculator_of(value: &Value) -> Result<Arc<DeterministicTwigIdCalculator>, Error> {
    value
        .as_object()
        .and_then(|object| object.downcast_ref::<IdCalculatorObject>())
        .map(|calculator| Arc::clone(&calculator.0))
        .ok_or_else(|| type_error(ID_CALCULATOR, value))
}

/// A shared service that holds the value its users copy.
struct Shared<T> {
    class: &'static str,
    value: T,
}

impl<T> fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.class)
    }
}

impl<T: Clone + Send + Sync + 'static> Shared<T> {
    fn value(class: &'static str, value: T) -> Value {
        Value::Object(Arc::new(Self { class, value }))
    }

    /// The value of a `class` service value.
    fn of(value: &Value, class: &'static str) -> Result<T, Error> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .filter(|service| service.class == class)
            .map(|service| service.value.clone())
            .ok_or_else(|| type_error(class, value))
    }
}

impl<T: Send + Sync + 'static> PhpObject for Shared<T> {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The `FingerprintCalculator` of a `ux.live_component.fingerprint_calculator`
/// service value (the secret and the hydration extensions: each user makes
/// its calculator).
fn fingerprint_calculator(value: &Value) -> Result<FingerprintCalculator, Error> {
    let (secret, extensions): (Vec<u8>, Value) = Shared::of(value, FINGERPRINT_CALCULATOR)?;
    FingerprintCalculator::new(&secret, hydration_extensions(extensions)).map_err(Error::from)
}

/// The extensions of a tagged iterator argument: their services are made
/// when they are first needed.
fn hydration_extensions(extensions: Value) -> Vec<Box<dyn HydrationExtensionInterface>> {
    if extensions.is_null() {
        Vec::new()
    } else {
        vec![Box::new(LazyHydrationExtensions::new(extensions))]
    }
}

/// The `LiveComponentStack` of a `ux.twig_component.live_component_stack`
/// service value: a stack over the same component stack.
fn live_component_stack(value: &Value) -> Result<LiveComponentStack, Error> {
    let stack: ComponentStack = Shared::of(value, LIVE_COMPONENT_STACK)?;
    Ok(LiveComponentStack::new(stack))
}

/// The component stack of a `ux.twig_component.component_stack` value.
fn component_stack(value: &Value) -> Result<ComponentStack, Error> {
    component_stack_of(value)
        .ok_or_else(|| type_error("Symfony\\UX\\TwigComponent\\ComponentStack", value))
}

/// The component factory of a `ux.twig_component.component_factory`
/// value, for the calling thread.
fn component_factory(value: &Value) -> Result<ComponentFactory, Error> {
    component_factory_of(value)
}

/// The `property_info` service: the extractors the container gives it,
/// read when the service is first used (the container does not create
/// the services of an iterator while it creates a service).
pub struct PropertyInfoObject {
    arguments: PhpArray,
    extractor: OnceLock<Arc<PropertyInfoExtractor>>,
}

impl fmt::Debug for PropertyInfoObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(PROPERTY_INFO_EXTRACTOR)
    }
}

impl PropertyInfoObject {
    /// The extractor.
    ///
    /// # Errors
    ///
    /// When an extractor of the arguments is not a `ReflectionExtractor`.
    pub fn extractor(&self) -> DiResult<Arc<PropertyInfoExtractor>> {
        if let Some(extractor) = self.extractor.get() {
            return Ok(Arc::clone(extractor));
        }
        let extractor = Arc::new(property_info_extractor(&self.arguments)?);
        Ok(Arc::clone(self.extractor.get_or_init(|| extractor)))
    }
}

impl PhpObject for PropertyInfoObject {
    fn class(&self) -> &str {
        PROPERTY_INFO_EXTRACTOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The `property_info` service as the metadata factory's type extractor.
struct ServiceTypeExtractor(Arc<PropertyInfoExtractor>);

impl PropertyTypeExtractor for ServiceTypeExtractor {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Result<Option<Type>, TypeException> {
        self.0.get_type(class, property, context)
    }
}

/// symfony-rs's `property_info` service as the metadata factory's type
/// extractor.
struct SharedTypeExtractor(Arc<dyn PropertyInfoService>);

impl PropertyTypeExtractor for SharedTypeExtractor {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Result<Option<Type>, TypeException> {
        self.0.get_type(class, property, context)
    }
}

/// The services of an `iterator` argument.
fn iterated(value: &Value) -> DiResult<Vec<Value>> {
    match value {
        Value::Array(values) => Ok(values.values().cloned().collect()),
        Value::Object(object) => object.downcast_ref::<RewindableGenerator>().map_or_else(
            || Ok(Vec::new()),
            |generator| {
                generator
                    .get_iterator()
                    .map(|item| item.map(|(_, service)| service))
                    .collect()
            },
        ),
        _ => Ok(Vec::new()),
    }
}

/// The `ReflectionExtractor`s of an `iterator` argument: the only
/// extractor that symfony-rs gives the container.
fn reflection_extractors(value: &Value) -> DiResult<Vec<Arc<ReflectionExtractor>>> {
    iterated(value)?
        .iter()
        .map(|service| {
            ReflectionExtractorObject::of(service).ok_or_else(|| {
                DiError::new(
                    ErrorKind::Other("LogicException".to_owned()),
                    format!(
                        "The Rust PropertyInfoExtractor takes ReflectionExtractor services, {} given.",
                        service.debug_type()
                    ),
                )
            })
        })
        .collect()
}

/// `new PropertyInfoExtractor($listExtractors, $typeExtractors,
/// $descriptionExtractors, $accessExtractors, $initializableExtractors)`.
fn property_info_extractor(arguments: &PhpArray) -> DiResult<PropertyInfoExtractor> {
    let list: Vec<Arc<dyn PropertyListExtractor>> = reflection_extractors(&argument(arguments, 0))?
        .into_iter()
        .map(|e| e as Arc<dyn PropertyListExtractor>)
        .collect();
    let types: Vec<Arc<dyn PropertyTypeExtractor>> =
        reflection_extractors(&argument(arguments, 1))?
            .into_iter()
            .map(|e| e as Arc<dyn PropertyTypeExtractor>)
            .collect();
    // ReflectionExtractor describes no property.
    let descriptions: Vec<Arc<dyn PropertyDescriptionExtractor>> = Vec::new();
    if !iterated(&argument(arguments, 2))?.is_empty() {
        return Err(DiError::new(
            ErrorKind::Other("LogicException".to_owned()),
            "The Rust PropertyInfoExtractor has no description extractors.".to_owned(),
        ));
    }
    let access: Vec<Arc<dyn PropertyAccessExtractor>> =
        reflection_extractors(&argument(arguments, 3))?
            .into_iter()
            .map(|e| e as Arc<dyn PropertyAccessExtractor>)
            .collect();
    let initializable: Vec<Arc<dyn PropertyInitializableExtractor>> =
        reflection_extractors(&argument(arguments, 4))?
            .into_iter()
            .map(|e| e as Arc<dyn PropertyInitializableExtractor>)
            .collect();
    Ok(PropertyInfoExtractor::new(
        list,
        types,
        descriptions,
        access,
        initializable,
    ))
}

/// `new LiveComponentMetadataFactory($componentFactory,
/// $propertyTypeExtractor, $typeResolver, $cache, $hookMethods)`: the type resolver is
/// `TypeResolver::create()`, as the container's resolvers are
/// type-info's own.
fn metadata_factory(arguments: &PhpArray) -> Result<LiveComponentMetadataFactory, Error> {
    let extractor = argument(arguments, 1);
    let extractor: Box<dyn PropertyTypeExtractor> =
        if let Some(extractor) = PropertyInfoExtractorObject::of(&extractor) {
            // symfony-rs's `property_info` service
            Box::new(SharedTypeExtractor(extractor))
        } else {
            Box::new(ServiceTypeExtractor(
                extractor
                    .as_object()
                    .and_then(|object| object.downcast_ref::<PropertyInfoObject>())
                    .ok_or_else(|| type_error(PROPERTY_INFO_EXTRACTOR, &extractor))?
                    .extractor()
                    .map_err(|e| Error::exception(e.class(), e.message()))?,
            ))
        };
    Ok(LiveComponentMetadataFactory::new(
        Box::new(component_factory(&argument(arguments, 0))?),
        extractor,
        TypeResolver::create(None),
        pool_of(&argument(arguments, 3)),
        match argument(arguments, 4) {
            Value::Array(hook_methods) => hook_methods,
            _ => PhpArray::new(),
        },
    ))
}

/// `new LiveComponentHydrator($hydrationExtensions, $propertyAccessor,
/// $liveComponentMetadataFactory, $serializer, $secret, $twig)`.
fn hydrator(arguments: &PhpArray) -> Result<LiveComponentHydrator, Error> {
    let extensions = hydration_extensions(argument(arguments, 0));
    let serializer = argument(arguments, 3);
    let serializer: Option<Box<dyn LiveSerializer>> = match serializer {
        Value::Null => None,
        serializer => Some(Box::new(ComponentSerializer::of(&serializer).ok_or_else(
            || {
                type_error(
                    "Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface|Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface|null",
                    &serializer,
                )
            },
        )?)),
    };
    LiveComponentHydrator::new(
        extensions,
        Box::new(property_accessor(&argument(arguments, 1))?),
        metadata_factory_of(&argument(arguments, 2))?,
        serializer,
        &text(&argument(arguments, 4)),
        escaper(&argument(arguments, 5))?,
    )
    .map_err(Error::from)
}

/// `new LiveControllerAttributesCreator($metadataFactory, $hydrator,
/// $attributeHelper, $idCalculator, $fingerprintCalculator,
/// $urlGenerator, $liveResponder, $templateMap,
/// $defaultFetchCredentials)`.
fn attributes_creator(arguments: &PhpArray) -> Result<LiveControllerAttributesCreator, Error> {
    let responder = live_responder_of(&argument(arguments, 6))?;
    Ok(LiveControllerAttributesCreator::new(
        metadata_factory_of(&argument(arguments, 0))?,
        hydrator_of(&argument(arguments, 1))?,
        Shared::of(&argument(arguments, 2), ATTRIBUTE_HELPER_FACTORY)?,
        id_calculator_of(&argument(arguments, 3))?,
        fingerprint_calculator(&argument(arguments, 4))?,
        Box::new(ServiceUrlGenerator::new(argument(arguments, 5))),
        responder,
        Shared::of(&argument(arguments, 7), TemplateMap::CLASS)?,
        &String::from_utf8_lossy(&text(&argument(arguments, 8))),
    ))
}

/// `new ChildComponentPartialRenderer($fingerprintCalculator,
/// $attributeHelperFactory, $twig, $container)`.
fn child_component_partial_renderer(
    arguments: &PhpArray,
) -> Result<ChildComponentPartialRenderer, Error> {
    let locator = argument(arguments, 3);
    Ok(ChildComponentPartialRenderer::new(
        fingerprint_calculator(&argument(arguments, 0))?,
        Shared::of(&argument(arguments, 1), ATTRIBUTE_HELPER_FACTORY)?,
        escaper(&argument(arguments, 2))?,
        Rc::new(component_factory(&locator_get(
            &locator,
            COMPONENT_FACTORY,
        )?)?),
        metadata_factory_of(&locator_get(&locator, METADATA_FACTORY)?)?,
        hydrator_of(&locator_get(&locator, HYDRATOR)?)?,
        attributes_creator_of(&locator_get(&locator, ATTRIBUTES_CREATOR)?)?,
    ))
}

/// `new RequestPropsExtractor($hydrator)`.
fn request_props_extractor(arguments: &PhpArray) -> Result<RequestPropsExtractor, Error> {
    Ok(RequestPropsExtractor::new(hydrator_of(&argument(
        arguments, 0,
    ))?))
}

/// The live services of a service locator (`ServiceSubscriberInterface`).
struct Locator(Value);

impl LiveServiceLocator for Locator {
    fn component_factory(&self) -> Result<ComponentFactory, Error> {
        component_factory(&locator_get(&self.0, COMPONENT_FACTORY)?)
    }

    fn metadata_factory(&self) -> Result<Rc<LiveComponentMetadataFactory>, Error> {
        metadata_factory_of(&locator_get(&self.0, METADATA_FACTORY)?)
    }

    fn hydrator(&self) -> Result<Rc<LiveComponentHydrator>, Error> {
        hydrator_of(&locator_get(&self.0, HYDRATOR)?)
    }

    fn attributes_creator(&self) -> Result<Rc<LiveControllerAttributesCreator>, Error> {
        attributes_creator_of(&locator_get(&self.0, ATTRIBUTES_CREATOR)?)
    }

    fn child_component_partial_renderer(&self) -> Result<Rc<ChildComponentPartialRenderer>, Error> {
        child_component_partial_renderer_of(&locator_get(
            &self.0,
            CHILD_COMPONENT_PARTIAL_RENDERER,
        )?)
    }

    fn deterministic_id_calculator(&self) -> Result<Arc<DeterministicTwigIdCalculator>, Error> {
        id_calculator_of(&locator_get(&self.0, ID_CALCULATOR)?)
    }

    fn request_props_extractor(&self) -> Result<Rc<RequestPropsExtractor>, Error> {
        request_props_extractor_of(&locator_get(&self.0, REQUEST_PROPS_EXTRACTOR)?)
    }

    fn router(&self) -> Result<Value, Error> {
        locator_get(&self.0, ROUTER_INTERFACE)
    }
}

/// A Twig error as the PHP exception it is.
fn twig_thrown(error: &Error) -> Thrown {
    Thrown::new(error.class(), PhpString::from(error.message()), 0)
}

/// `LiveComponentSubscriber`'s service locator.
impl LiveComponentContainer for Locator {
    fn metadata_for(&self, name: &str) -> Result<ComponentMetadata, Thrown> {
        let factory = locator_get(&self.0, COMPONENT_FACTORY)
            .and_then(|f| component_factory_of(&f))
            .map_err(|e| twig_thrown(&e))?;
        factory
            .metadata_for(name.as_bytes())
            .map_err(|e| twig_thrown(&e))
    }

    fn get(&self, name: &str) -> Result<php_value::Object, Thrown> {
        let factory = locator_get(&self.0, COMPONENT_FACTORY)
            .and_then(|f| component_factory_of(&f))
            .map_err(|e| twig_thrown(&e))?;
        factory.get(name.as_bytes()).map_err(|e| twig_thrown(&e))
    }

    fn render(&self, mounted: &MountedComponentHandle) -> Result<Vec<u8>, Thrown> {
        let service = locator_get(&self.0, COMPONENT_RENDERER).map_err(|e| twig_thrown(&e))?;
        let renderer = component_renderer_of(&service).map_err(|e| twig_thrown(&e))?;
        let twig = component_renderer_twig_of(&service).map_err(|e| twig_thrown(&e))?;
        let environment = EnvironmentObject::of(&twig)
            .ok_or_else(|| twig_thrown(&type_error("Twig\\Environment", &twig)))?;
        environment
            .with_environment(|env| renderer.render(env, mounted))
            .map_err(|e| twig_thrown(&e))
    }

    fn hydrate(
        &self,
        component: &php_value::Object,
        props: PhpArray,
        updated: &PhpArray,
        name: &str,
        props_from_parent: PhpArray,
    ) -> Result<ComponentAttributes, Thrown> {
        let factory = LiveServiceLocator::metadata_factory(self).map_err(|e| twig_thrown(&e))?;
        let metadata = factory.get_metadata(name.as_bytes()).map_err(|e| match e {
            MetadataError::Twig(e) => twig_thrown(&e),
            MetadataError::Thrown(thrown) => thrown,
        })?;
        let hydrator = LiveServiceLocator::hydrator(self).map_err(|e| twig_thrown(&e))?;
        hydrator.hydrate(component, props, updated, &metadata, props_from_parent)
    }

    fn is_action_allowed(
        &self,
        component: &php_value::Object,
        action: &str,
    ) -> Result<bool, Thrown> {
        LiveServiceLocator::metadata_factory(self)
            .map(|factory| factory.is_action_allowed(component, action))
            .map_err(|e| twig_thrown(&e))
    }

    fn pre_re_render_methods(&self, component: &php_value::Object) -> Result<Vec<String>, Thrown> {
        LiveServiceLocator::metadata_factory(self)
            .map(|factory| factory.pre_re_render_methods(component))
            .map_err(|e| twig_thrown(&e))
    }

    fn render_root_element(&self, mounted: &MountedComponentHandle) -> Result<Vec<u8>, Thrown> {
        let render = || -> Result<Vec<u8>, Error> {
            let metadata =
                LiveServiceLocator::component_factory(self)?.metadata_for(mounted.name())?;
            let attributes_collection = self
                .attributes_creator()?
                .attributes_for_rendering(mounted, &metadata, false, None)?;
            let attributes = ComponentAttributes::new(
                attributes_collection.to_array()?,
                escaper(&locator_get(&self.0, TWIG_ENVIRONMENT)?)?,
            );
            Ok([
                b"<div".as_slice(),
                attributes.to_html()?.as_bytes(),
                b"></div>",
            ]
            .concat())
        };
        render().map_err(|e| twig_thrown(&e))
    }
}

/// The services `RequestInitializeSubscriber`'s constructor takes.
struct RequestInitializeServices {
    metadata_factory: Value,
    request_props_extractor: Value,
}

impl LiveServiceLocator for RequestInitializeServices {
    fn metadata_factory(&self) -> Result<Rc<LiveComponentMetadataFactory>, Error> {
        metadata_factory_of(&self.metadata_factory)
    }

    fn request_props_extractor(&self) -> Result<Rc<RequestPropsExtractor>, Error> {
        request_props_extractor_of(&self.request_props_extractor)
    }
}

/// The `TemplateCacheWarmer` service (`isOptional()`, `warmUp()`).
#[derive(Debug)]
struct TemplateCacheWarmerObject(TemplateCacheWarmer);

impl PhpObject for TemplateCacheWarmerObject {
    fn class(&self) -> &str {
        TemplateCacheWarmer::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["isOptional".to_owned(), "warmUp".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("isOptional") {
            return Some(Ok(Value::Bool(self.0.is_optional())));
        }
        if !name.eq_ignore_ascii_case("warmUp") {
            return None;
        }
        let cache_dir = arguments.first().map_or_else(Vec::new, text);
        let build_dir = match arguments.get(1) {
            None | Some(Value::Null) => None,
            Some(dir) => Some(String::from_utf8_lossy(&text(dir)).into_owned()),
        };
        Some(
            self.0
                .warm_up(&String::from_utf8_lossy(&cache_dir), build_dir.as_deref())
                .map(|preload| Value::Array(PhpArray::list(preload.into_iter().map(Value::from)))),
        )
    }
}

/// The `LiveComponentMetadataCacheWarmer` service (`isOptional()`,
/// `warmUp()`).
#[derive(Debug)]
struct MetadataCacheWarmerObject(LiveComponentMetadataCacheWarmer);

impl PhpObject for MetadataCacheWarmerObject {
    fn class(&self) -> &str {
        LiveComponentMetadataCacheWarmer::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["isOptional".to_owned(), "warmUp".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("isOptional") {
            return Some(Ok(Value::Bool(self.0.is_optional())));
        }
        name.eq_ignore_ascii_case("warmUp").then(|| {
            self.0
                .warm_up()
                .map(|preload| Value::Array(PhpArray::list(preload.into_iter().map(Value::from))))
        })
    }
}

/// `new TemplateCacheWarmer($templateIterator, $cacheFilename, $secret)`:
/// the iterator is the `twig.template_iterator` service
/// (`getIterator()`).
#[expect(
    clippy::unnecessary_wraps,
    reason = "a class constructor of the container, which can fail"
)]
fn new_template_cache_warmer(arguments: &PhpArray) -> DiResult<Value> {
    let iterator = argument(arguments, 0);
    let names = move || match call(&iterator, "getIterator", &[]) {
        Ok(Value::Array(names)) => names
            .values()
            .map(|name| String::from_utf8_lossy(&text(name)).into_owned())
            .collect(),
        _ => Vec::new(),
    };
    let warmer = TemplateCacheWarmer::new(
        names,
        String::from_utf8_lossy(&text(&argument(arguments, 1))).into_owned(),
        String::from_utf8_lossy(&text(&argument(arguments, 2))).into_owned(),
    );
    Ok(Value::Object(Arc::new(TemplateCacheWarmerObject(warmer))))
}

/// `new LiveComponentDebugCommand($metadataFactory, $liveComponentList)`.
fn new_debug_command(arguments: &PhpArray) -> DiResult<Value> {
    let factory = argument(arguments, 0);
    let live_component_list = match argument(arguments, 1) {
        Value::Array(list) => list,
        other => {
            return Err(di_error(&Error::exception(
                "TypeError",
                format!(
                    "{}::__construct(): Argument #2 ($liveComponentList) must be of type array, {} given",
                    live_component_debug_command::CLASS,
                    other.debug_type()
                ),
            )));
        }
    };
    let closure: MetadataFactoryClosure = Arc::new(move || {
        metadata_factory_of(&factory).map_err(|e| ConsoleError::Other {
            class: e.class().to_owned(),
            message: e.to_string(),
        })
    });
    let command = LiveComponentDebugCommand::command(closure, &live_component_list)
        .map_err(|e| DiError::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
    Ok(SharedCommand::new(command).to_value())
}

/// A subscriber as the container's service.
fn subscriber(subscriber: Arc<dyn EventSubscriber>) -> Value {
    CallableObject::subscriber(subscriber).into_value()
}

/// A Twig error as the container's error, for the constructors.
fn built<T>(result: Result<T, Error>) -> DiResult<T> {
    result.map_err(|e| di_error(&e))
}

fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> DiResult<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the constructors of the bundle's run-time
/// services.
#[expect(clippy::too_many_lines, reason = "one constructor per service")]
pub fn register_classes(registry: &mut ClassRegistry) {
    // The build script includes the file of the extension without the
    // runtime, so the extension cannot give this list itself.
    functions::add(named_functions!(
        "::symfony_ux_live_component::twig::live_component_runtime",
        crate::twig::live_component_runtime,
        [component_url_function, live_action_function]
    ));
    super::hydration_extensions::register_classes(registry);
    for class in [
        METADATA_FACTORY,
        HYDRATOR,
        ATTRIBUTES_CREATOR,
        CHILD_COMPONENT_PARTIAL_RENDERER,
        REQUEST_PROPS_EXTRACTOR,
    ] {
        add(registry, class, move |arguments| {
            Ok(LiveService::value(class, arguments))
        });
    }
    // the `ux.live_component.form.type.live_collection` form type
    add(registry, live_collection_type::CLASS, |_| {
        Ok(form_type_value(Arc::new(LiveCollectionType)))
    });
    add(registry, component_validator::CLASS, |arguments| {
        Ok(Value::Object(Arc::new(ComponentValidatorObject(Arc::new(
            ComponentValidator::new(argument(arguments, 0)),
        )))))
    });
    add(registry, ID_CALCULATOR, |arguments| {
        let stack = built(component_stack(&argument(arguments, 0)))?;
        Ok(Value::Object(Arc::new(IdCalculatorObject(Arc::new(
            DeterministicTwigIdCalculator::new(stack),
        )))))
    });
    add(registry, FINGERPRINT_CALCULATOR, |arguments| {
        let secret = text(&argument(arguments, 0));
        // upstream's constructor checks nothing; the first use does
        Ok(Shared::value(
            FINGERPRINT_CALCULATOR,
            (secret, argument(arguments, 1)),
        ))
    });
    add(registry, ATTRIBUTE_HELPER_FACTORY, |_| {
        Ok(Shared::value(
            ATTRIBUTE_HELPER_FACTORY,
            TwigAttributeHelperFactory::new(),
        ))
    });
    add(registry, LIVE_RESPONDER, |_| {
        Ok(Value::Object(Arc::new(LiveResponderObject(Handle::new(
            LiveResponder::new(),
        )))))
    });
    add(
        registry,
        LiveComponentMetadataCacheWarmer::CLASS,
        |arguments| {
            let classes = match argument(arguments, 1) {
                Value::Array(classes) => classes
                    .values()
                    .map(|class| String::from_utf8_lossy(&text(class)).into_owned())
                    .collect(),
                _ => Vec::new(),
            };
            Ok(Value::Object(Arc::new(MetadataCacheWarmerObject(
                LiveComponentMetadataCacheWarmer::new(
                    Arc::new(Locator(argument(arguments, 0))),
                    classes,
                ),
            ))))
        },
    );
    add(
        registry,
        live_request_csrf_token_manager::CLASS,
        |arguments| {
            let decorated = argument(arguments, 0);
            let decorated = token_manager_of(&decorated)
                .ok_or_else(|| di_error(&type_error(CSRF_TOKEN_MANAGER_INTERFACE, &decorated)))?;
            let request_stack = argument(arguments, 1);
            let request_stack = RequestStackObject::stack(&request_stack)
                .ok_or_else(|| di_error(&type_error("RequestStack", &request_stack)))?;
            Ok(token_manager_value(Arc::new(
                LiveRequestCsrfTokenManager::new(decorated, request_stack),
            )))
        },
    );
    add(registry, TemplateMap::CLASS, |arguments| {
        let file = String::from_utf8_lossy(&text(&argument(arguments, 0))).into_owned();
        let map = TemplateMap::new(&file).map_err(|e| di_error(&Error::from(e)))?;
        Ok(Shared::value(TemplateMap::CLASS, map))
    });
    add(registry, LIVE_COMPONENT_STACK, |arguments| {
        let stack = built(component_stack(&argument(arguments, 0)))?;
        Ok(Shared::value(LIVE_COMPONENT_STACK, stack))
    });
    add(
        registry,
        TemplateCacheWarmer::CLASS,
        new_template_cache_warmer,
    );
    add(registry, live_component_runtime::CLASS, |arguments| {
        let arguments = arguments.clone();
        Ok(RuntimeObject::value(
            live_component_runtime::CLASS,
            move || {
                let stimulus_helper = argument(&arguments, 4);
                let stimulus_helper = stimulus_helper_of(&stimulus_helper)
                    .ok_or_else(|| type_error("StimulusHelper", &stimulus_helper))?;
                let runtime: Runtime = Rc::new(LiveComponentRuntime::new(
                    hydrator_of(&argument(&arguments, 0))?,
                    component_factory(&argument(&arguments, 1))?,
                    Box::new(ServiceUrlGenerator::new(argument(&arguments, 2))),
                    metadata_factory_of(&argument(&arguments, 3))?,
                    stimulus_helper,
                ));
                Ok(runtime)
            },
        ))
    });
    add(registry, EXTENSION, |_| {
        Ok(ExtensionObject::value(EXTENSION, || {
            let extension: Rc<dyn Extension> = Rc::new(LiveComponentExtension);
            Ok(extension)
        }))
    });
    add(
        registry,
        live_component_debug_command::CLASS,
        new_debug_command,
    );
    add(registry, batch_action_controller::CLASS, |arguments| {
        let kernel = argument(arguments, 0);
        BatchActionControllerObject::value(&kernel).ok_or_else(|| {
            di_error(&type_error(
                "Symfony\\Component\\HttpKernel\\HttpKernelInterface",
                &kernel,
            ))
        })
    });
    register_subscribers(registry);
}

/// The constructors of the event subscribers.
fn register_subscribers(registry: &mut ClassRegistry) {
    add(registry, DATA_MODEL_PROPS_SUBSCRIBER, |arguments| {
        let stack = built(live_component_stack(&argument(arguments, 0)))?;
        let accessor = built(property_accessor(&argument(arguments, 1)))?;
        Ok(subscriber(Arc::new(DataModelPropsSubscriber::new(
            stack,
            Box::new(accessor),
        ))))
    });
    add(registry, INTERCEPT_CHILD_SUBSCRIBER, |arguments| {
        let stack = built(live_component_stack(&argument(arguments, 0)))?;
        Ok(subscriber(Arc::new(
            InterceptChildComponentRenderSubscriber::new(
                stack,
                Arc::new(Locator(argument(arguments, 1))),
            ),
        )))
    });
    add(registry, ADD_LIVE_ATTRIBUTES_SUBSCRIBER, |arguments| {
        let stack = built(component_stack(&argument(arguments, 0)))?;
        let map = built(Shared::of(&argument(arguments, 1), TemplateMap::CLASS))?;
        let escaper = built(escaper(&argument(arguments, 2)))?;
        Ok(subscriber(Arc::new(AddLiveAttributesSubscriber::new(
            stack,
            map,
            escaper,
            Arc::new(Locator(argument(arguments, 3))),
        ))))
    });
    add(registry, REQUEST_INITIALIZE_SUBSCRIBER, |arguments| {
        let request_stack = argument(arguments, 0);
        let request_stack = RequestStackObject::stack(&request_stack)
            .ok_or_else(|| di_error(&type_error("RequestStack", &request_stack)))?;
        let accessor = built(property_accessor(&argument(arguments, 3)))?;
        Ok(subscriber(Arc::new(RequestInitializeSubscriber::new(
            request_stack,
            Arc::new(RequestInitializeServices {
                metadata_factory: argument(arguments, 1),
                request_props_extractor: argument(arguments, 2),
            }),
            Box::new(accessor),
        ))))
    });
    add(registry, live_component_subscriber::CLASS, |arguments| {
        let test_mode = argument(arguments, 1).is_truthy();
        Ok(subscriber(Arc::new(LiveComponentSubscriber::new(
            Arc::new(Locator(argument(arguments, 0))),
            test_mode,
        ))))
    });
    add(registry, live_url_subscriber::CLASS, |arguments| {
        Ok(subscriber(Arc::new(LiveUrlSubscriber::new(Arc::new(
            Locator(argument(arguments, 0)),
        )))))
    });
    add(registry, DEFER_SUBSCRIBER, |_| {
        Ok(subscriber(Arc::new(DeferLiveComponentSubscriber::new())))
    });
}

/// Declares to `registry` the constructors of the `property_info` and
/// `type_info.resolver` services, which symfony-rs does not have yet.
///
/// A `PropertyInfoExtractor` over the container's `ReflectionExtractor`s,
/// and a `TypeResolver` that the metadata factory replaces with
/// `TypeResolver::create()`.
pub fn register_property_info_classes(registry: &mut ClassRegistry) {
    // symfony-rs's own constructor, where the registry has it
    // (`symfony_framework_bundle::run_time_classes()`), stays.
    if registry
        .class(PROPERTY_INFO_EXTRACTOR)
        .is_none_or(|class| class.constructor.is_none())
    {
        add(registry, PROPERTY_INFO_EXTRACTOR, |arguments| {
            Ok(Value::Object(Arc::new(PropertyInfoObject {
                arguments: arguments.clone(),
                extractor: OnceLock::new(),
            })))
        });
    }
    add(registry, TYPE_RESOLVER, |_| {
        Ok(Shared::value(TYPE_RESOLVER, ()))
    });
}
