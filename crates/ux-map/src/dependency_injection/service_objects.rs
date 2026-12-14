//! The objects of the bundle's run-time services and their constructors.
//!
//! The renderer factory (`Renderer`) and the renderers it makes, the
//! null renderer factory, the UX Icons renderer, and the Twig extension
//! and runtime (an `ExtensionObject` and a `RuntimeObject`; the runtime
//! is also the `ux:map` component renderer, whose `render()` other
//! services call).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects; twig shares its extensions and runtimes (Rc)"
)]

use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_twig_bridge::service::{ExtensionObject, RuntimeObject};
use symfony_ux_icons::exception::Error as IconError;
use symfony_ux_icons::icon_renderer_interface::IconRendererInterface;
use twig::extension::Extension;
use twig::runtime_loader::Runtime;

use crate::error::Error;
use crate::icon::ux_icon_renderer::{self, UxIconRenderer};
use crate::map::Map;
use crate::php::{
    RENDERER_FACTORY_INTERFACE, RENDERER_INTERFACE, RendererFactoryObject, RendererObject,
};
use crate::renderer::null_renderer_factory::{self, NullRendererFactory};
use crate::renderer::renderer::{self, Renderer};
use crate::renderer::renderer_factory_interface::RendererFactoryInterface;
use crate::renderer::renderer_interface::RendererInterface;
use crate::renderer::renderers::Renderers;
use crate::twig::map_extension::{self, MapExtension};
use crate::twig::map_runtime::{self, MapRuntime};

/// The `.ux_map.ux_icons.renderer` service.
#[derive(Debug, Clone)]
pub struct UxIconRendererObject(pub Arc<UxIconRenderer>);

impl UxIconRendererObject {
    /// The icon renderer of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<UxIconRenderer>> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| Arc::clone(&object.0))
    }
}

impl PhpObject for UxIconRendererObject {
    fn class(&self) -> &str {
        ux_icon_renderer::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// UX Icons' `.ux_icons.icon_renderer` service, called through its
/// `renderIcon()` method.
#[derive(Debug)]
struct ServiceIconRenderer(Object);

impl IconRendererInterface for ServiceIconRenderer {
    fn render_icon(&self, name: &str, attributes: &PhpArray) -> Result<String, IconError> {
        let result = self.0.call_method(
            "renderIcon",
            &[Value::from(name), Value::Array(attributes.clone())],
        );
        match result {
            Some(Ok(svg)) => Ok(svg
                .to_php_string()
                .map_or_else(String::new, |svg| svg.to_string_lossy().into_owned())),
            Some(Err(thrown)) => Err(IconError::Thrown {
                runtime: thrown.class.contains("RuntimeException")
                    || thrown.class.ends_with("IconNotFoundException"),
                class: thrown.class,
                message: thrown.message.to_string_lossy().into_owned(),
            }),
            None => Err(IconError::Thrown {
                class: String::from("Error"),
                message: format!("Call to undefined method {}::renderIcon()", self.0.class()),
                runtime: false,
            }),
        }
    }
}

/// The `ux_map.renderer_factory` service (`Renderer`): its factories
/// come from a `tagged_iterator`, made when the service is first used.
#[derive(Debug, Clone)]
pub struct RendererServiceObject {
    factories: Value,
    renderer: Arc<OnceLock<Result<Arc<Renderer>, Error>>>,
}

impl RendererServiceObject {
    /// The renderer over `factories` (an array or a `tagged_iterator`).
    #[must_use]
    pub fn new(factories: Value) -> Self {
        Self {
            factories,
            renderer: Arc::new(OnceLock::new()),
        }
    }

    /// The renderer.
    ///
    /// # Errors
    ///
    /// A factory that is no `RendererFactoryInterface`, or the
    /// container's exceptions while it makes the factories.
    pub fn renderer(&self) -> Result<Arc<Renderer>, Error> {
        self.renderer
            .get_or_init(|| {
                let factories = iterated(&self.factories)?
                    .iter()
                    .map(|factory| {
                        RendererFactoryObject::of(factory).ok_or_else(|| {
                            Error::new(
                                "TypeError",
                                format!(
                                    "A renderer factory must implement {}, {} given.",
                                    RENDERER_FACTORY_INTERFACE,
                                    factory.debug_type()
                                ),
                            )
                        })
                    })
                    .collect::<Result<Vec<Arc<dyn RendererFactoryInterface>>, Error>>()?;
                Ok(Arc::new(Renderer::new(factories)))
            })
            .clone()
    }

    /// `fromStrings($dsns)`.
    fn call_from_strings(&self, dsns: &Value) -> Result<Value, Error> {
        let Value::Array(dsns) = dsns else {
            return Err(Error::new(
                "TypeError",
                format!(
                    "{}::fromStrings(): Argument #1 ($dsns) must be of type array, {} given",
                    renderer::CLASS,
                    dsns.debug_type()
                ),
            ));
        };
        let dsns = dsns
            .iter()
            .map(|(name, dsn)| {
                let name = match name {
                    Key::Int(int) => PhpString::from(int.to_string()),
                    Key::Str(name) => name.clone(),
                };
                (name, dsn.to_php_string().unwrap_or_default())
            })
            .collect::<Vec<_>>();
        // The factories are services of a `tagged_iterator`, which the
        // container cannot make while it makes this service (the factory
        // call is inside its creation): the renderers are made on first use.
        Ok(RendererObject::value(Arc::new(DeferredRenderers {
            service: self.clone(),
            dsns,
            renderers: OnceLock::new(),
        })))
    }

    /// `fromString($dsn)`.
    fn call_from_string(&self, dsn: &Value) -> Result<Value, Error> {
        let renderer = self
            .renderer()?
            .from_string(dsn.to_php_string().unwrap_or_default())?;
        Ok(RendererObject::value(renderer))
    }
}

/// The `Renderers` that `fromStrings($dsns)` returns, made when it is
/// first used (see [`RendererServiceObject`]).
#[derive(Debug)]
pub struct DeferredRenderers {
    service: RendererServiceObject,
    dsns: Vec<(PhpString, PhpString)>,
    renderers: OnceLock<Result<Renderers, Error>>,
}

impl DeferredRenderers {
    /// The renderers.
    ///
    /// # Errors
    ///
    /// The errors of `fromStrings()`: a bad DSN, or a factory that does
    /// not support it.
    pub fn renderers(&self) -> Result<&Renderers, Error> {
        self.renderers
            .get_or_init(|| {
                self.service
                    .renderer()?
                    .from_strings(self.dsns.iter().cloned())
            })
            .as_ref()
            .map_err(Clone::clone)
    }
}

impl RendererInterface for DeferredRenderers {
    fn render_map(&self, map: &mut Map, attributes: &PhpArray) -> Result<String, Error> {
        self.renderers()?.render_map(map, attributes)
    }

    fn to_php_string(&self) -> String {
        self.renderers()
            .map_or_else(|_| String::new(), RendererInterface::to_php_string)
    }
}

impl PhpObject for RendererServiceObject {
    fn class(&self) -> &str {
        renderer::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec![String::from("fromStrings"), String::from("fromString")]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = arguments.first().cloned().unwrap_or_default();
        let result = match name.to_ascii_lowercase().as_str() {
            "fromstrings" => self.call_from_strings(&argument),
            "fromstring" => self.call_from_string(&argument),
            _ => return None,
        };
        Some(result.map_err(Thrown::from))
    }
}

/// The services of an `iterable` argument.
fn iterated(value: &Value) -> Result<Vec<Value>, Error> {
    match value {
        Value::Array(values) => Ok(values.values().cloned().collect()),
        Value::Object(object) => object.downcast_ref::<RewindableGenerator>().map_or_else(
            || Ok(Vec::new()),
            |generator| {
                generator
                    .get_iterator()
                    .map(|item| item.map(|(_, service)| service))
                    .collect::<DiResult<Vec<_>>>()
                    .map_err(|e| Error::new("Error", e.to_string()))
            },
        ),
        _ => Ok(Vec::new()),
    }
}

/// The runtime service's PHP methods: `render($args)` (as the component
/// renderer) and `renderMap()`.
#[derive(Debug, Clone)]
struct MapRuntimeObject(MapRuntime);

impl PhpObject for MapRuntimeObject {
    fn class(&self) -> &str {
        map_runtime::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec![String::from("render"), String::from("renderMap")]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let result = match name.to_ascii_lowercase().as_str() {
            "render" => {
                let props = match arguments.first() {
                    Some(Value::Array(props)) => props.clone(),
                    _ => PhpArray::new(),
                };
                self.0.render(&props)
            }
            "rendermap" => map_runtime::RenderMapArguments::from_values(arguments)
                .and_then(|arguments| self.0.render_map(&arguments)),
            _ => return None,
        };
        Some(
            result
                .map(|html| Value::String(PhpString::from(html)))
                .map_err(Thrown::from),
        )
    }
}

/// Argument `index` of a constructor.
fn argument(arguments: &PhpArray, index: i64) -> Value {
    arguments.get(&Key::Int(index)).cloned().unwrap_or_default()
}

/// PHP's `TypeError` for argument `position` of `class`'s constructor.
fn type_error(class: &str, position: usize, name: &str, ty: &str, value: &Value) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{position} (${name}) must be of type {ty}, {} given",
            value.debug_type()
        ),
    )
}

/// `new UxIconRenderer($renderer)`.
fn new_ux_icon_renderer(arguments: &PhpArray) -> DiResult<Value> {
    let renderer: Option<Arc<dyn IconRendererInterface>> = match argument(arguments, 0) {
        Value::Null => None,
        Value::Object(object) => Some(Arc::new(ServiceIconRenderer(object))),
        other => {
            return Err(type_error(
                ux_icon_renderer::CLASS,
                1,
                "renderer",
                "?Symfony\\UX\\Icons\\IconRendererInterface",
                &other,
            ));
        }
    };
    Ok(Value::Object(new_object(UxIconRendererObject(Arc::new(
        UxIconRenderer::new(renderer),
    )))))
}

/// `new NullRendererFactory($availableBridges)`.
fn new_null_renderer_factory(arguments: &PhpArray) -> DiResult<Value> {
    let bridges = match argument(arguments, 0) {
        Value::Array(bridges) => bridges
            .values()
            .map(|name| {
                name.to_php_string()
                    .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
            })
            .collect(),
        Value::Null => Vec::new(),
        other => {
            return Err(type_error(
                null_renderer_factory::CLASS,
                1,
                "availableBridges",
                "array",
                &other,
            ));
        }
    };
    Ok(RendererFactoryObject::value(
        null_renderer_factory::CLASS,
        Arc::new(NullRendererFactory::new(bridges)),
    ))
}

/// `new MapRuntime($renderer)`.
fn new_map_runtime(arguments: &PhpArray) -> DiResult<Value> {
    let value = argument(arguments, 0);
    let renderer: Arc<dyn RendererInterface> = RendererObject::of(&value).ok_or_else(|| {
        type_error(
            map_runtime::CLASS,
            1,
            "renderer",
            RENDERER_INTERFACE,
            &value,
        )
    })?;
    let runtime = MapRuntime::new(renderer);
    let object: Object = new_object(MapRuntimeObject(runtime.clone()));
    Ok(RuntimeObject::with_object(
        map_runtime::CLASS,
        move || {
            let runtime: Runtime = Rc::new(runtime.clone());
            Ok(runtime)
        },
        object,
    ))
}

/// A class constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Declares to `registry` the constructors of the bundle's run-time
/// services.
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 5] = [
        (ux_icon_renderer::CLASS, new_ux_icon_renderer),
        (renderer::CLASS, |arguments| {
            Ok(Value::Object(new_object(RendererServiceObject::new(
                argument(arguments, 0),
            ))))
        }),
        (null_renderer_factory::CLASS, new_null_renderer_factory),
        (map_runtime::CLASS, new_map_runtime),
        (map_extension::CLASS, |_| {
            Ok(ExtensionObject::value(map_extension::CLASS, || {
                let extension: Rc<dyn Extension> = Rc::new(MapExtension);
                Ok(extension)
            }))
        }),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
