//! The package's objects as PHP values: a [`Map`] that a Twig context
//! holds (`'map' => $map`), and the renderers and renderer factories that
//! the container's services hold.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "renderers are shared services (Arc), as PHP shares objects"
)]

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::value::new_object;
use php_value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::dependency_injection::service_objects::DeferredRenderers;
use crate::error::Error;
use crate::map::{self, Map};
use crate::renderer::null_renderer::NullRenderer;
use crate::renderer::renderer_factory_interface::RendererFactoryInterface;
use crate::renderer::renderer_interface::RendererInterface;
use crate::renderer::renderers::{self, Renderers};

/// The interface every renderer implements.
pub const RENDERER_INTERFACE: &str = "Symfony\\UX\\Map\\Renderer\\RendererInterface";

/// The interface every renderer factory implements.
pub const RENDERER_FACTORY_INTERFACE: &str = "Symfony\\UX\\Map\\Renderer\\RendererFactoryInterface";

/// A [`Map`] object: PHP passes objects by handle, so the renderer's
/// changes (the options it sets) stay on the map.
#[derive(Debug)]
pub struct MapObject(Mutex<Map>);

impl MapObject {
    /// The map as a PHP value.
    #[must_use]
    pub fn value(map: Map) -> Value {
        Value::Object(new_object(Self(Mutex::new(map))))
    }

    /// The map object of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<&Self> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
    }

    /// The map.
    pub fn lock(&self) -> MutexGuard<'_, Map> {
        recover(self.0.lock())
    }
}

/// The value inside a lock whose holder panicked: a map stays valid,
/// as each change is one assignment.
#[expect(
    clippy::disallowed_methods,
    reason = "the map stays valid after a panic: each change is one assignment"
)]
fn recover<T>(result: Result<T, PoisonError<T>>) -> T {
    result.unwrap_or_else(PoisonError::into_inner)
}

impl PhpObject for MapObject {
    fn class(&self) -> &str {
        map::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The class name of a renderer, as `$renderer::class` gives it.
fn renderer_class(renderer: &dyn RendererInterface) -> &'static str {
    let any: &dyn Any = renderer;
    if any.is::<Renderers>() || any.is::<DeferredRenderers>() {
        renderers::CLASS
    } else if any.is::<NullRenderer>() {
        "Symfony\\UX\\Map\\Renderer\\NullRenderer"
    } else {
        RENDERER_INTERFACE
    }
}

/// A renderer service (`RendererInterface`).
#[derive(Debug, Clone)]
pub struct RendererObject(pub Arc<dyn RendererInterface>);

impl RendererObject {
    /// The renderer as a PHP value.
    #[must_use]
    pub fn value(renderer: Arc<dyn RendererInterface>) -> Value {
        Value::Object(new_object(Self(renderer)))
    }

    /// The renderer of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<dyn RendererInterface>> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| Arc::clone(&object.0))
    }
}

impl PhpObject for RendererObject {
    fn class(&self) -> &str {
        renderer_class(self.0.as_ref())
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(RENDERER_INTERFACE)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.0.to_php_string()))
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn methods(&self) -> Vec<String> {
        vec![String::from("renderMap"), String::from("__toString")]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "rendermap" => {
                let Some(map) = arguments.first().and_then(MapObject::of) else {
                    return Some(Err(Error::new(
                        "TypeError",
                        format!(
                            "{RENDERER_INTERFACE}::renderMap(): Argument #1 ($map) must be of type {}, {} given",
                            map::CLASS,
                            arguments.first().map_or_else(|| "null".into(), Value::debug_type)
                        ),
                    )
                    .into()));
                };
                let attributes = match arguments.get(1) {
                    Some(Value::Array(attributes)) => attributes.clone(),
                    _ => PhpArray::new(),
                };
                let mut map = map.lock();
                Some(
                    self.0
                        .render_map(&mut map, &attributes)
                        .map(|html| Value::String(PhpString::from(html)))
                        .map_err(Thrown::from),
                )
            }
            "__tostring" => Some(Ok(Value::String(PhpString::from(self.0.to_php_string())))),
            _ => None,
        }
    }
}

/// A renderer factory service (`RendererFactoryInterface`).
#[derive(Clone)]
pub struct RendererFactoryObject {
    /// The factory.
    pub factory: Arc<dyn RendererFactoryInterface>,
    class: &'static str,
}

impl fmt::Debug for RendererFactoryObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RendererFactoryObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl RendererFactoryObject {
    /// The factory of class `class` as a PHP value.
    #[must_use]
    pub fn value(class: &'static str, factory: Arc<dyn RendererFactoryInterface>) -> Value {
        Value::Object(new_object(Self { factory, class }))
    }

    /// The factory of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<dyn RendererFactoryInterface>> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| Arc::clone(&object.factory))
    }
}

impl PhpObject for RendererFactoryObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(RENDERER_FACTORY_INTERFACE)
    }
}
