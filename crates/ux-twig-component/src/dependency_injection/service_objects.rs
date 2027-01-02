//! The constructors of the bundle's run-time services.
//!
//! A booted container calls them: `ux.twig_component.component_template_finder`,
//! `component_factory`, `component_properties`, `component_stack`,
//! `component_renderer`, `twig.component_runtime`,
//! `twig.component_extension`, `twig.lexer` and the
//! `component_logger_listener` subscriber.
//!
//! Twig and the services that render with it are bound to the thread of
//! their environment, while container services are shared. So the
//! renderer, the factory, the properties and the template finder are
//! [`DeferredService`]s: each keeps its constructor arguments, and
//! `ComponentRuntime` (a twig-bridge `RuntimeObject`) builds them on the
//! thread of each environment that renders a component
//! ([`component_factory_of`] and [`component_renderer_of`] build them for
//! other packages' services). The stack is one shared
//! [`ComponentStackObject`]: every renderer pushes on it and the live
//! subscribers read it. The
//! extension and the lexer are twig-bridge `ExtensionObject` and
//! `LexerObject` services. Classes of components are declared with
//! [`register_component_class`], as PHP's reflection finds them.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig shares its extensions and runtimes (Rc); services are shared (Arc)"
)]

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

use php_value::object::is_instance;
use php_value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use psr_cache::CacheItemPoolInterface;
use psr_container::{ContainerInterface, Throwable};
use symfony_cache::php_files_adapter::{PhpFilesAdapter, PhpFilesAdapterObject};
use symfony_cache::{AdapterInterface, CacheItem};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::dependency_injection::{CallableObject, full_dispatcher_of};
use symfony_property_access::dependency_injection::PropertyAccessorObject;
use symfony_twig_bridge::service::{
    EnvironmentObject, ExtensionObject, LexerObject, RuntimeObject,
};
use twig::Source;
use twig::error::Error;
use twig::extension::Extension;
use twig::loader::Loader;
use twig::runtime::escaper::EscaperRuntime;
use twig::runtime_loader::Runtime;

use crate::attribute::ComponentClass;
use crate::component_factory::{
    ComponentFactory, ComponentFactorySettings, SharedComponentTemplateFinder,
};
use crate::component_properties::ComponentProperties;
use crate::component_renderer::ComponentRenderer;
use crate::component_renderer_interface::ComponentRendererInterface;
use crate::component_stack::ComponentStack;
use crate::component_template_finder::ComponentTemplateFinder;
use crate::component_template_finder_interface::ComponentTemplateFinderInterface;
use crate::event_listener::twig_component_logger_listener::{
    self as logger_listener, TwigComponentLoggerListener,
};
use crate::twig::component_extension::ComponentExtension;
use crate::twig::component_lexer::ComponentLexer;
use crate::twig::component_runtime::{self, ComponentNameRenderer, ComponentRuntime};
use crate::twig::interpreted;

/// `Symfony\UX\TwigComponent\ComponentTemplateFinder`.
pub const COMPONENT_TEMPLATE_FINDER: &str = "Symfony\\UX\\TwigComponent\\ComponentTemplateFinder";
/// `Symfony\UX\TwigComponent\ComponentTemplateFinderInterface`.
pub const COMPONENT_TEMPLATE_FINDER_INTERFACE: &str =
    "Symfony\\UX\\TwigComponent\\ComponentTemplateFinderInterface";
/// `Symfony\UX\TwigComponent\ComponentFactory`.
pub const COMPONENT_FACTORY: &str = "Symfony\\UX\\TwigComponent\\ComponentFactory";
/// `Symfony\UX\TwigComponent\ComponentProperties`.
pub const COMPONENT_PROPERTIES: &str = "Symfony\\UX\\TwigComponent\\ComponentProperties";
/// `Symfony\UX\TwigComponent\ComponentStack`.
pub const COMPONENT_STACK: &str = "Symfony\\UX\\TwigComponent\\ComponentStack";
/// `Symfony\UX\TwigComponent\ComponentRenderer`.
pub const COMPONENT_RENDERER: &str = "Symfony\\UX\\TwigComponent\\ComponentRenderer";
/// `Symfony\UX\TwigComponent\ComponentRendererInterface`.
pub const COMPONENT_RENDERER_INTERFACE: &str =
    "Symfony\\UX\\TwigComponent\\ComponentRendererInterface";
/// `Symfony\Contracts\Service\ResetInterface`.
const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";
/// `Symfony\UX\TwigComponent\Twig\ComponentExtension`.
pub const COMPONENT_EXTENSION: &str = "Symfony\\UX\\TwigComponent\\Twig\\ComponentExtension";
/// `Symfony\UX\TwigComponent\Twig\ComponentLexer`.
pub const COMPONENT_LEXER: &str = "Symfony\\UX\\TwigComponent\\Twig\\ComponentLexer";

/// The component classes, by name.
static COMPONENT_CLASSES: LazyLock<Mutex<BTreeMap<String, ComponentClass>>> =
    LazyLock::new(Mutex::default);

/// Declares a component class, as PHP's reflection finds it, for the
/// `component_properties` service of a container.
pub fn register_component_class(class: ComponentClass) {
    // a poisoned registry stays as a failed registration left it
    if let Ok(mut classes) = COMPONENT_CLASSES.lock() {
        classes.insert(class.info.name.clone(), class);
    }
}

fn component_classes() -> Vec<ComponentClass> {
    COMPONENT_CLASSES
        .lock()
        .map_or_default(|classes| classes.values().cloned().collect())
}

/// A service that each thread builds from its constructor arguments.
#[derive(Debug)]
pub struct DeferredService {
    class: &'static str,
    arguments: PhpArray,
    /// For the factory: the `$config` and `$componentTemplateFinder` that
    /// the factories of every thread share, made by the first one.
    factory_settings: OnceLock<ComponentFactorySettings>,
}

impl DeferredService {
    fn value(class: &'static str, arguments: &PhpArray) -> Value {
        Value::Object(Arc::new(Self {
            class,
            arguments: arguments.clone(),
            factory_settings: OnceLock::new(),
        }))
    }

    /// The constructor arguments of the `class` service `value` holds.
    fn arguments(value: &Value, class: &str) -> Result<PhpArray, Error> {
        Self::of(value, class).map(|service| service.arguments.clone())
    }

    /// The `class` service `value` holds.
    fn of<'a>(value: &'a Value, class: &str) -> Result<&'a Self, Error> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .filter(|service| service.class == class)
            .ok_or_else(|| {
                Error::exception(
                    "TypeError",
                    format!(
                        "A {class} service was expected, {} given.",
                        value.debug_type()
                    ),
                )
            })
    }
}

impl PhpObject for DeferredService {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let interfaces: &[&str] = match self.class {
            COMPONENT_TEMPLATE_FINDER => &[COMPONENT_TEMPLATE_FINDER_INTERFACE],
            COMPONENT_FACTORY => &[RESET_INTERFACE],
            COMPONENT_RENDERER => &[COMPONENT_RENDERER_INTERFACE, RESET_INTERFACE],
            _ => &[],
        };
        interfaces.iter().any(|i| i.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        let methods: &[&str] = match self.class {
            COMPONENT_TEMPLATE_FINDER => &["findAnonymousComponentTemplate"],
            COMPONENT_PROPERTIES => &["warmup"],
            // the services resetter calls reset() (kernel.reset)
            COMPONENT_FACTORY => &["reset"],
            COMPONENT_RENDERER => &["createAndRender", "reset"],
            _ => &[],
        };
        methods.iter().map(|&method| method.to_owned()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let result = match self.class {
            COMPONENT_TEMPLATE_FINDER
                if name.eq_ignore_ascii_case("findAnonymousComponentTemplate") =>
            {
                let template = component_template_finder(&self.arguments)
                    .find_anonymous_component_template(&bytes(arguments.first()));
                return Some(template.map(optional_string).map_err(|e| e.to_thrown()));
            }
            COMPONENT_RENDERER if name.eq_ignore_ascii_case("createAndRender") => {
                let output = create_and_render(&self.arguments, arguments);
                return Some(output.map_err(|e| e.to_thrown()));
            }
            COMPONENT_PROPERTIES if name.eq_ignore_ascii_case("warmup") => {
                component_properties(&self.arguments).and_then(|properties| properties.warmup())
            }
            COMPONENT_FACTORY if name.eq_ignore_ascii_case("reset") => {
                component_factory(self).and_then(|factory| factory.reset())
            }
            COMPONENT_RENDERER if name.eq_ignore_ascii_case("reset") => {
                component_renderer(&self.arguments).and_then(|renderer| renderer.reset())
            }
            _ => return None,
        };
        Some(result.map(|()| Value::Null).map_err(|e| e.to_thrown()))
    }
}

/// The `ux.twig_component.component_stack` service: one stack that the
/// renderers of every thread and the live subscribers share, as PHP
/// shares the service.
#[derive(Debug)]
pub struct ComponentStackObject(pub ComponentStack);

impl PhpObject for ComponentStackObject {
    fn class(&self) -> &str {
        COMPONENT_STACK
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The stack of a `ux.twig_component.component_stack` service value (the
/// same stack: a clone shares it).
#[must_use]
pub fn component_stack_of(value: &Value) -> Option<ComponentStack> {
    value
        .as_object()
        .and_then(|object| object.downcast_ref::<ComponentStackObject>())
        .map(|stack| stack.0.clone())
}

/// A `ux.twig_component.component_factory` service value, as a factory of
/// the calling thread.
///
/// # Errors
///
/// When `value` is not that service, or its arguments are not services
/// of the expected classes.
pub fn component_factory_of(value: &Value) -> Result<ComponentFactory, Error> {
    component_factory(DeferredService::of(value, COMPONENT_FACTORY)?)
}

/// A `ux.twig_component.component_renderer` service value, as a renderer
/// of the calling thread.
///
/// # Errors
///
/// When `value` is not that service, or its arguments are not services
/// of the expected classes.
pub fn component_renderer_of(value: &Value) -> Result<ComponentRenderer, Error> {
    component_renderer(&DeferredService::arguments(value, COMPONENT_RENDERER)?)
}

/// The `twig` service a `ux.twig_component.component_renderer` service
/// value renders with (its first constructor argument).
///
/// # Errors
///
/// When `value` is not that service.
pub fn component_renderer_twig_of(value: &Value) -> Result<Value, Error> {
    Ok(argument(
        &DeferredService::arguments(value, COMPONENT_RENDERER)?,
        0,
    ))
}

/// The text of an argument.
fn bytes(value: Option<&Value>) -> Vec<u8> {
    value
        .and_then(Value::to_php_string)
        .unwrap_or_default()
        .as_bytes()
        .to_vec()
}

/// A `?string`.
fn optional_string(text: Option<Vec<u8>>) -> Value {
    text.map_or(Value::Null, |text| Value::String(PhpString::from(text)))
}

/// `createAndRender($name, $props)` of the renderer made with `service`,
/// in the environment that it got.
fn create_and_render(service: &PhpArray, arguments: &[Value]) -> Result<Value, Error> {
    let twig = argument(service, 0);
    let environment = EnvironmentObject::of(&twig).ok_or_else(|| {
        Error::exception(
            "TypeError",
            format!(
                "A Twig\\Environment service was expected, {} given.",
                twig.debug_type()
            ),
        )
    })?;
    let props = arguments.get(1).and_then(Value::as_array).cloned();
    let output = component_renderer(service)?.create_and_render(
        &*environment.environment()?,
        &bytes(arguments.first()),
        props.unwrap_or_default(),
    )?;
    Ok(Value::String(PhpString::from(output)))
}

/// A constructor argument, by position.
fn argument(arguments: &PhpArray, position: i64) -> Value {
    arguments
        .get(&Key::Int(position))
        .cloned()
        .unwrap_or_default()
}

fn array_argument(arguments: &PhpArray, position: i64) -> PhpArray {
    match argument(arguments, position) {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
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

/// The container's Twig loader service (`twig.loader.native_filesystem`)
/// as the template finder asks it: `exists()`.
struct ServiceLoader(Value);

impl Loader for ServiceLoader {
    fn class(&self) -> &str {
        self.0.as_object().map_or("", |object| object.class())
    }

    fn get_source_context(&self, name: &[u8]) -> Result<Source, Error> {
        Err(Error::loader(
            format!(
                "The template finder reads no source (\"{}\").",
                String::from_utf8_lossy(name)
            ),
            -1,
            None,
        ))
    }

    fn get_cache_key(&self, name: &[u8]) -> Result<Vec<u8>, Error> {
        Ok(name.to_vec())
    }

    fn is_fresh(&self, _name: &[u8], _time: i64) -> Result<bool, Error> {
        Ok(true)
    }

    fn exists(&self, name: &[u8]) -> bool {
        call(&self.0, "exists", &[Value::String(PhpString::from(name))])
            .is_ok_and(|exists| exists.is_truthy())
    }
}

/// A service locator of the container, as PSR-11 asks it.
struct ServiceContainer(Value);

impl ContainerInterface for ServiceContainer {
    fn get(&self, id: &[u8]) -> Result<Value, Throwable> {
        call(&self.0, "get", &[Value::String(PhpString::from(id))])
            .map_err(|e| Arc::new(e) as Throwable)
    }

    fn has(&self, id: &[u8]) -> bool {
        call(&self.0, "has", &[Value::String(PhpString::from(id))]).is_ok_and(|has| has.is_truthy())
    }
}

/// The container's `PhpFilesAdapter` pool (`cache.ux.twig_component`)
/// as the component properties' cache.
struct ServicePool(Arc<PhpFilesAdapter>);

impl CacheItemPoolInterface for ServicePool {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, psr_cache::Throwable> {
        self.0.get_item(key)
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, psr_cache::Throwable> {
        self.0.get_items(keys)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, psr_cache::Throwable> {
        self.0.has_item(key)
    }

    fn clear(&self) -> bool {
        self.0.clear()
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, psr_cache::Throwable> {
        self.0.delete_item(key)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, psr_cache::Throwable> {
        self.0.delete_items(keys)
    }

    fn save(&self, item: &CacheItem) -> bool {
        self.0.save(item)
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.0.save_deferred(item)
    }

    fn commit(&self) -> bool {
        self.0.commit()
    }
}

impl AdapterInterface for ServicePool {
    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        self.0.clear_prefix(prefix)
    }

    fn debug_type(&self) -> String {
        self.0.debug_type()
    }
}

/// A component renderer of the `ComponentRuntime` locator (`->render($props)`).
struct ServiceNameRenderer(Value);

impl ComponentNameRenderer for ServiceNameRenderer {
    fn render(&self, props: &PhpArray) -> Result<Vec<u8>, Error> {
        let output = call(&self.0, "render", &[Value::Array(props.clone())])?;
        Ok(output
            .to_php_string()
            .unwrap_or_default()
            .as_bytes()
            .to_vec())
    }
}

/// `new ComponentTemplateFinder($loader, $anonymousDirectory)`.
fn component_template_finder(arguments: &PhpArray) -> ComponentTemplateFinder<ServiceLoader> {
    let directory = argument(arguments, 1)
        .to_php_string()
        .unwrap_or_default()
        .as_bytes()
        .to_vec();
    ComponentTemplateFinder::new(ServiceLoader(argument(arguments, 0)), directory)
}

/// A template finder of an application's own class, such as one that
/// decorates the finder of this package.
struct OwnTemplateFinder(Value);

impl ComponentTemplateFinderInterface for OwnTemplateFinder {
    fn find_anonymous_component_template(&self, name: &[u8]) -> Result<Option<Vec<u8>>, Error> {
        let name = Value::String(PhpString::from(name));
        let template = call(&self.0, "findAnonymousComponentTemplate", &[name])?;
        Ok((!template.is_null()).then(|| bytes(Some(&template))))
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0
            .as_object()
            .is_some_and(|object| is_instance(&**object, class))
    }
}

/// The `ComponentTemplateFinderInterface` service of an argument.
fn template_finder(value: &Value) -> Result<SharedComponentTemplateFinder, Error> {
    if let Ok(arguments) = DeferredService::arguments(value, COMPONENT_TEMPLATE_FINDER) {
        return Ok(Arc::new(component_template_finder(&arguments)));
    }
    let is_finder = value
        .as_object()
        .is_some_and(|object| object.instance_of(COMPONENT_TEMPLATE_FINDER_INTERFACE));
    if !is_finder {
        return Err(Error::exception(
            "TypeError",
            format!(
                "A {COMPONENT_TEMPLATE_FINDER_INTERFACE} service was expected, {} given.",
                value.debug_type()
            ),
        ));
    }
    Ok(Arc::new(OwnTemplateFinder(value.clone())))
}

/// The `PropertyAccessor` service of an argument.
fn property_accessor(
    value: &Value,
) -> Result<Arc<symfony_property_access::PropertyAccessor>, Error> {
    PropertyAccessorObject::of(value).ok_or_else(|| {
        Error::exception(
            "TypeError",
            format!(
                "A PropertyAccessor service was expected, {} given.",
                value.debug_type()
            ),
        )
    })
}

/// `new ComponentProperties($propertyAccessor, $classMetadata, $cache)`.
fn component_properties(arguments: &PhpArray) -> Result<ComponentProperties, Error> {
    let cache = argument(arguments, 2);
    let cache: Option<Box<dyn AdapterInterface>> = match &cache {
        Value::Null => None,
        Value::Object(object) => match object.downcast_ref::<PhpFilesAdapterObject>() {
            Some(pool) => Some(Box::new(ServicePool(Arc::clone(&pool.0)))),
            None => {
                return Err(Error::exception(
                    "LogicException",
                    format!(
                        "The Rust ComponentProperties takes a PhpFilesAdapter pool, {} given.",
                        object.class()
                    ),
                ));
            }
        },
        other => {
            return Err(Error::exception(
                "TypeError",
                format!("A cache pool was expected, {} given.", other.debug_type()),
            ));
        }
    };
    ComponentProperties::new(
        Box::new(property_accessor(&argument(arguments, 0))?),
        component_classes(),
        &array_argument(arguments, 1),
        cache,
    )
}

/// `CompiledEventDispatcher::class`.
const COMPILED_EVENT_DISPATCHER: &str =
    "Symfony\\Component\\EventDispatcher\\CompiledEventDispatcher";

/// `new ComponentFactory($componentTemplateFinder, $components,
/// $propertyAccessor, $eventDispatcher, $config, $classMap, $twig,
/// $listenerScopes)`: the factory escapes with the environment's charset.
fn component_factory(service: &DeferredService) -> Result<ComponentFactory, Error> {
    let arguments = &service.arguments;
    let settings = if let Some(settings) = service.factory_settings.get() {
        settings.clone()
    } else {
        let settings = ComponentFactorySettings::new(
            template_finder(&argument(arguments, 0))?,
            array_argument(arguments, 4),
        );
        service.factory_settings.get_or_init(|| settings).clone()
    };
    let dispatcher = event_dispatcher(&argument(arguments, 3))?;
    let charset = call(&argument(arguments, 6), "getCharset", &[])?
        .to_php_string()
        .unwrap_or_default();
    let factory = ComponentFactory::with_settings(
        settings,
        Box::new(ServiceContainer(argument(arguments, 1))),
        Box::new(property_accessor(&argument(arguments, 2))?),
        Box::new(dispatcher),
        array_argument(arguments, 5),
        EscaperRuntime::new(charset.as_bytes()),
    )
    .with_listener_scopes(array_argument(arguments, 7));
    Ok(
        if argument(arguments, 3)
            .as_object()
            .is_some_and(|dispatcher| dispatcher.instance_of(COMPILED_EVENT_DISPATCHER))
        {
            factory.without_runtime_listeners()
        } else {
            factory
        },
    )
}

/// The `event_dispatcher` service of an argument.
fn event_dispatcher(
    value: &Value,
) -> Result<Arc<dyn symfony_event_dispatcher::EventDispatcherInterface>, Error> {
    full_dispatcher_of(value).ok_or_else(|| {
        Error::exception(
            "TypeError",
            format!(
                "An EventDispatcher service was expected, {} given.",
                value.debug_type()
            ),
        )
    })
}

/// `new ComponentRenderer($twig, $dispatcher, $factory,
/// $componentProperties, $componentStack)`.
fn component_renderer(arguments: &PhpArray) -> Result<ComponentRenderer, Error> {
    let factory = argument(arguments, 2);
    let properties = DeferredService::arguments(&argument(arguments, 3), COMPONENT_PROPERTIES)?;
    let stack = component_stack_of(&argument(arguments, 4)).ok_or_else(|| {
        Error::exception(
            "TypeError",
            format!(
                "A {COMPONENT_STACK} service was expected, {} given.",
                argument(arguments, 4).debug_type()
            ),
        )
    })?;
    Ok(ComponentRenderer::new(
        Box::new(event_dispatcher(&argument(arguments, 1))?),
        component_factory(DeferredService::of(&factory, COMPONENT_FACTORY)?)?,
        component_properties(&properties)?,
        stack,
    ))
}

/// The renderers of the `ComponentRuntime` locator, by lower-case name.
fn name_renderers(
    locator: &Value,
) -> Result<HashMap<Vec<u8>, Box<dyn ComponentNameRenderer>>, Error> {
    let Some(locator) = locator
        .as_object()
        .and_then(|object| object.downcast_ref::<ServiceLocator>())
    else {
        return Ok(HashMap::new());
    };
    let mut renderers: HashMap<Vec<u8>, Box<dyn ComponentNameRenderer>> = HashMap::new();
    for (name, _) in locator.get_provided_services() {
        let service = locator
            .get(&name)
            .map_err(|e| Error::exception(e.class(), e.message()))?;
        renderers.insert(
            name.to_ascii_lowercase().into_bytes(),
            Box::new(ServiceNameRenderer(service)),
        );
    }
    Ok(renderers)
}

fn di_error(class: &str, message: String) -> DiError {
    DiError::new(ErrorKind::Other(class.to_owned()), message)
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
pub fn register_classes(registry: &mut ClassRegistry) {
    for class in [
        COMPONENT_TEMPLATE_FINDER,
        COMPONENT_FACTORY,
        COMPONENT_PROPERTIES,
        COMPONENT_RENDERER,
    ] {
        add(registry, class, move |arguments| {
            Ok(DeferredService::value(class, arguments))
        });
    }
    add(registry, COMPONENT_STACK, |_| {
        Ok(Value::Object(Arc::new(ComponentStackObject(
            ComponentStack::new(),
        ))))
    });
    add(registry, component_runtime::CLASS, |arguments| {
        let renderer = DeferredService::arguments(&argument(arguments, 0), COMPONENT_RENDERER)
            .map_err(|e| di_error(e.class(), String::from_utf8_lossy(e.message()).into_owned()))?;
        let locator = argument(arguments, 1);
        Ok(RuntimeObject::value(component_runtime::CLASS, move || {
            let runtime: Runtime = Rc::new(ComponentRuntime::new(
                component_renderer(&renderer)?,
                name_renderers(&locator)?,
            ));
            Ok(runtime)
        }))
    });
    interpreted::register();
    add(registry, COMPONENT_EXTENSION, |_| {
        Ok(ExtensionObject::value(COMPONENT_EXTENSION, || {
            let extension: Rc<dyn Extension> = Rc::new(ComponentExtension::default());
            Ok(extension)
        }))
    });
    add(registry, COMPONENT_LEXER, |_| {
        Ok(LexerObject::value(COMPONENT_LEXER, ComponentLexer::lexer))
    });
    add(registry, logger_listener::CLASS, |_| {
        Ok(CallableObject::subscriber(Arc::new(TwigComponentLoggerListener::new())).into_value())
    });
}
