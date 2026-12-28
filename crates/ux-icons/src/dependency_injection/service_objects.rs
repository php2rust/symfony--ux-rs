//! The Rust constructors of the package's service classes.
//!
//! A container that creates its services from a class registry (a booted
//! kernel) gets `IconFactory`, the registries, `IconRenderer`,
//! `ChainIconFinder`, `IconCacheWarmer` and `WarmCacheCommand` (the Iconify
//! services and commands are in [`super::iconify_services`]). Each service is a PHP object
//! ([`IconRegistryObject`], [`IconRendererObject`], [`IconFinderObject`],
//! [`IconCacheWarmerObject`]) that
//! the other services and the tests call through `PhpObject` methods or
//! downcast to the Rust value. The cache pool argument is the container's
//! `PhpFilesAdapter` (the `cache.system` pools).
//!
//! Upstream: none

#[expect(
    clippy::disallowed_types,
    reason = "an IconCacheWarmer service shares its CacheIconRegistry, as PHP shares objects"
)]
use std::sync::Arc;
use std::{fmt, iter};

use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use psr_cache::Throwable;
use symfony_cache::CacheItem;
use symfony_cache::php_files_adapter::{PhpFilesAdapter, PhpFilesAdapterObject};
use symfony_cache_contracts::{CacheInterface, Callback};
use symfony_console::application::SharedCommand;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind, Result as DiResult};

use super::iconify_services::{ICONIFY_ON_DEMAND_REGISTRY, SharedPrefetch};
use crate::command::warm_cache_command::{CLASS as WARM_CACHE_COMMAND, WarmCacheCommand};
use crate::exception::{Error, IconNotFoundException, icon_not_found_exception};
use crate::finder::chain_icon_finder::ChainIconFinder;
use crate::icon::{self, Icon};
use crate::icon_cache_warmer::{IconCacheWarmer, WarmIcons};
use crate::icon_factory::IconFactory;
use crate::icon_finder_interface::{IconFinderInterface, IconNames};
use crate::icon_registry_interface::IconRegistryInterface;
use crate::icon_renderer::{IconRenderer, IconRendererOptions};
use crate::icon_renderer_interface::IconRendererInterface;
use crate::registry::cache_icon_registry::CacheIconRegistry;
use crate::registry::chain_icon_registry::{ChainIconRegistry, RegistryIter};
use crate::registry::local_svg_icon_registry::LocalSvgIconRegistry;

/// `Symfony\UX\Icons\IconFactory`.
pub const ICON_FACTORY: &str = "Symfony\\UX\\Icons\\IconFactory";
/// `Symfony\UX\Icons\IconRenderer`.
pub const ICON_RENDERER: &str = "Symfony\\UX\\Icons\\IconRenderer";
/// `Symfony\UX\Icons\IconRendererInterface`.
pub const ICON_RENDERER_INTERFACE: &str = "Symfony\\UX\\Icons\\IconRendererInterface";
/// `Symfony\UX\Icons\IconRegistryInterface`.
pub const ICON_REGISTRY_INTERFACE: &str = "Symfony\\UX\\Icons\\IconRegistryInterface";
/// `Symfony\UX\Icons\Registry\CacheIconRegistry`.
pub const CACHE_ICON_REGISTRY: &str = "Symfony\\UX\\Icons\\Registry\\CacheIconRegistry";
/// `Symfony\UX\Icons\Registry\ChainIconRegistry`.
pub const CHAIN_ICON_REGISTRY: &str = "Symfony\\UX\\Icons\\Registry\\ChainIconRegistry";
/// `Symfony\UX\Icons\Registry\LocalSvgIconRegistry`.
pub const LOCAL_SVG_ICON_REGISTRY: &str = "Symfony\\UX\\Icons\\Registry\\LocalSvgIconRegistry";
/// `Symfony\UX\Icons\Finder\ChainIconFinder`.
pub const CHAIN_ICON_FINDER: &str = "Symfony\\UX\\Icons\\Finder\\ChainIconFinder";
/// `Symfony\UX\Icons\IconFinderInterface`.
pub const ICON_FINDER_INTERFACE: &str = "Symfony\\UX\\Icons\\IconFinderInterface";
/// `Symfony\UX\Icons\IconCacheWarmer`.
pub const ICON_CACHE_WARMER: &str = "Symfony\\UX\\Icons\\IconCacheWarmer";
/// `Symfony\Component\HttpKernel\CacheWarmer\CacheWarmerInterface`.
const CACHE_WARMER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface";
/// `Symfony\Component\HttpKernel\CacheWarmer\WarmableInterface`.
const WARMABLE_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface";
/// `Symfony\Contracts\Service\ResetInterface`.
const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";

/// A constructor argument, by position or by name.
pub(super) fn argument(arguments: &PhpArray, position: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
}

/// An `array` constructor argument (`[]` when absent).
fn array_argument(arguments: &PhpArray, position: i64, name: &str) -> PhpArray {
    match argument(arguments, position, name) {
        Some(Value::Array(array)) => array,
        _ => PhpArray::new(),
    }
}

/// `(string) $value`.
pub(super) fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// The `TypeError` of an object argument of another class.
fn type_error(class: &str, position: i64, name: &str, expected: &str, given: &Value) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {expected}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// An object constructor argument.
pub(super) fn object_argument(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    name: &str,
    expected: &str,
) -> DiResult<Object> {
    match argument(arguments, position, name) {
        Some(Value::Object(object)) => Ok(object),
        other => Err(type_error(
            class,
            position,
            name,
            expected,
            &other.unwrap_or_default(),
        )),
    }
}

/// The package's error as a thrown PHP exception.
pub(super) fn thrown(error: &Error) -> Thrown {
    Thrown::new(error.class().to_owned(), error.message().to_owned(), 0)
}

/// A thrown PHP exception as the package's error.
fn from_thrown(thrown: &Thrown) -> Error {
    let message = thrown.message.to_string_lossy().into_owned();
    if thrown
        .class
        .trim_start_matches('\\')
        .eq_ignore_ascii_case(icon_not_found_exception::CLASS)
    {
        return IconNotFoundException::new(message).into();
    }
    Error::Thrown {
        class: thrown.class.clone(),
        message,
        runtime: thrown.class.ends_with("RuntimeException")
            || thrown.class.ends_with("NotFoundException"),
    }
}

/// A registry the container gives: an [`IconRegistryObject`], or another
/// object with a `get($name)` method.
pub struct ServiceRegistry(Object);

impl fmt::Debug for ServiceRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ServiceRegistry({})", self.0.class())
    }
}

impl IconRegistryInterface for ServiceRegistry {
    fn get(&self, name: &str) -> Result<Icon, Error> {
        if let Some(registry) = self.0.downcast_ref::<IconRegistryObject>() {
            return registry.get(name);
        }
        match self.0.call_method("get", &[Value::from(name)]) {
            Some(Ok(value)) => {
                if let Value::Object(icon) = &value
                    && let Some(icon) = icon.downcast_ref::<Icon>()
                {
                    return Ok(icon.clone());
                }
                Err(Error::Thrown {
                    class: "TypeError".to_owned(),
                    message: format!(
                        "{}::get(): Return value must be of type {}, {} returned",
                        self.0.class(),
                        icon::CLASS,
                        value.debug_type()
                    ),
                    runtime: false,
                })
            }
            Some(Err(e)) => Err(from_thrown(&e)),
            None => Err(Error::Thrown {
                class: "Error".to_owned(),
                message: format!("Call to undefined method {}::get()", self.0.class()),
                runtime: false,
            }),
        }
    }
}

/// The container's `PhpFilesAdapter` pool, as a `CacheInterface`.
#[derive(Debug)]
pub struct ServicePool(PhpFilesAdapterObject);

impl ServicePool {
    /// The pool of a cache service, if it is a `PhpFilesAdapter`.
    pub(super) fn of(cache: &Object) -> Option<Self> {
        cache
            .downcast_ref::<PhpFilesAdapterObject>()
            .map(|pool| Self(PhpFilesAdapterObject(pool.0.clone())))
    }
}

impl CacheInterface for ServicePool {
    type Item = CacheItem;

    fn get(
        &self,
        key: &[u8],
        callback: &mut Callback<'_, Self::Item>,
        beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> Result<Value, Throwable> {
        <PhpFilesAdapter as CacheInterface>::get(&self.0.0, key, callback, beta, metadata)
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        <PhpFilesAdapter as CacheInterface>::delete(&self.0.0, key)
    }
}

/// The `CacheIconRegistry` of the container's services.
pub type ServiceCacheIconRegistry = CacheIconRegistry<ServiceRegistry, ServicePool>;

/// The registries of the container's services.
#[expect(
    clippy::disallowed_types,
    reason = "an IconCacheWarmer service shares its CacheIconRegistry, as PHP shares objects"
)]
enum Registry {
    LocalSvg(LocalSvgIconRegistry),
    Chain(ChainIconRegistry),
    Cache(Arc<ServiceCacheIconRegistry>),
}

/// A registry service: `LocalSvgIconRegistry`, `ChainIconRegistry` or
/// `CacheIconRegistry`.
pub struct IconRegistryObject {
    registry: Registry,
}

impl fmt::Debug for IconRegistryObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.class())
    }
}

impl IconRegistryObject {
    /// `reset()` of a `CacheIconRegistry`; nothing for the others.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn reset(&self) -> Result<(), Error> {
        match &self.registry {
            Registry::Cache(registry) => registry.reset(),
            Registry::LocalSvg(_) | Registry::Chain(_) => Ok(()),
        }
    }
}

impl IconRegistryObject {
    /// The registry of a `LocalSvgIconRegistry` service.
    pub(super) const fn local_svg(&self) -> Option<&LocalSvgIconRegistry> {
        match &self.registry {
            Registry::LocalSvg(registry) => Some(registry),
            Registry::Chain(_) | Registry::Cache(_) => None,
        }
    }
}

impl IconRegistryInterface for IconRegistryObject {
    fn get(&self, name: &str) -> Result<Icon, Error> {
        match &self.registry {
            Registry::LocalSvg(registry) => registry.get(name),
            Registry::Chain(registry) => registry.get(name),
            Registry::Cache(registry) => registry.get(name),
        }
    }
}

impl PhpObject for IconRegistryObject {
    fn class(&self) -> &str {
        match &self.registry {
            Registry::LocalSvg(_) => LOCAL_SVG_ICON_REGISTRY,
            Registry::Chain(_) => CHAIN_ICON_REGISTRY,
            Registry::Cache(_) => CACHE_ICON_REGISTRY,
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class())
            || class.eq_ignore_ascii_case(ICON_REGISTRY_INTERFACE)
            || (matches!(self.registry, Registry::Cache(_))
                && class.eq_ignore_ascii_case(RESET_INTERFACE))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = vec!["get".to_owned()];
        match &self.registry {
            Registry::LocalSvg(_) => methods.push("has".to_owned()),
            Registry::Cache(_) => methods.push("reset".to_owned()),
            Registry::Chain(_) => {}
        }
        methods
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name_argument = || arguments.first().map_or_default(text);
        Some(match (name.to_ascii_lowercase().as_str(), &self.registry) {
            ("get", _) => self
                .get(&name_argument())
                .map(|icon| Value::Object(new_object(icon)))
                .map_err(|e| thrown(&e)),
            ("has", Registry::LocalSvg(registry)) => registry
                .has(&name_argument())
                .map(Value::Bool)
                .map_err(|e| thrown(&e)),
            ("reset", Registry::Cache(registry)) => registry
                .reset()
                .map(|()| Value::Null)
                .map_err(|e| thrown(&e)),
            _ => return None,
        })
    }
}

/// The `IconRenderer` service.
#[derive(Debug)]
pub struct IconRendererObject(IconRenderer);

impl IconRendererObject {
    /// The renderer.
    #[must_use]
    pub const fn renderer(&self) -> &IconRenderer {
        &self.0
    }
}

impl PhpObject for IconRendererObject {
    fn class(&self) -> &str {
        ICON_RENDERER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [ICON_RENDERER, ICON_RENDERER_INTERFACE, RESET_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        vec!["renderIcon".to_owned(), "reset".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "rendericon" => {
                let name = arguments.first().map_or_default(text);
                let attributes = match arguments.get(1) {
                    Some(Value::Array(attributes)) => attributes.clone(),
                    _ => PhpArray::new(),
                };
                self.0
                    .render_icon(&name, &attributes)
                    .map(Value::from)
                    .map_err(|e| thrown(&e))
            }
            "reset" => {
                self.0.reset();
                Ok(Value::Null)
            }
            _ => return None,
        })
    }
}

/// The `IconFactory` service (stateless).
#[derive(Debug)]
pub struct IconFactoryObject;

impl PhpObject for IconFactoryObject {
    fn class(&self) -> &str {
        ICON_FACTORY
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `new LocalSvgIconRegistry($iconFactory, $iconDir, $iconSetPaths)`.
fn new_local_svg_icon_registry(arguments: &PhpArray) -> DiResult<Value> {
    let factory = object_argument(
        arguments,
        LOCAL_SVG_ICON_REGISTRY,
        0,
        "iconFactory",
        ICON_FACTORY,
    )?;
    if factory.downcast_ref::<IconFactoryObject>().is_none() {
        return Err(type_error(
            LOCAL_SVG_ICON_REGISTRY,
            0,
            "iconFactory",
            ICON_FACTORY,
            &Value::Object(factory),
        ));
    }
    let dir = argument(arguments, 1, "iconDir").map_or_default(|v| text(&v));
    let set_paths = array_argument(arguments, 2, "iconSetPaths")
        .iter()
        .map(|(prefix, path)| (text(&prefix.to_value()), text(path)))
        .collect();
    Ok(Value::Object(new_object(IconRegistryObject {
        registry: Registry::LocalSvg(LocalSvgIconRegistry::new(
            IconFactory::new(),
            dir,
            set_paths,
        )),
    })))
}

/// The objects of an `iterable` argument (a `tagged_iterator`'s
/// `RewindableGenerator`, or an array).
fn objects(iterable: &Value) -> Result<Vec<Object>, Error> {
    let values: Vec<Value> = match iterable {
        Value::Array(array) => array.values().cloned().collect(),
        Value::Object(object) => match object.downcast_ref::<RewindableGenerator>() {
            Some(generator) => generator
                .get_iterator()
                .map(|entry| entry.map(|(_, value)| value))
                .collect::<Result<_, _>>()
                .map_err(|e| Error::Thrown {
                    class: e.class(),
                    message: e.message(),
                    runtime: false,
                })?,
            None => Vec::new(),
        },
        _ => Vec::new(),
    };
    Ok(values
        .into_iter()
        .filter_map(|value| match value {
            Value::Object(object) => Some(object),
            _ => None,
        })
        .collect())
}

/// The registries of an `iterable` argument, each created when the pass
/// reaches it.
fn registries(iterable: &Value) -> RegistryIter {
    let to_registry = |value: Value| match value {
        Value::Object(object) => Some(Ok(
            Box::new(ServiceRegistry(object)) as Box<dyn IconRegistryInterface>
        )),
        _ => None,
    };
    match iterable {
        Value::Array(array) => {
            #[expect(
                clippy::needless_collect,
                reason = "the iterator owns the values: the array is borrowed"
            )]
            let values: Vec<Value> = array.values().cloned().collect();
            Box::new(values.into_iter().filter_map(to_registry))
        }
        Value::Object(object) => match object.downcast_ref::<RewindableGenerator>() {
            Some(generator) => Box::new(generator.get_iterator().filter_map(
                move |entry| match entry {
                    Ok((_, value)) => to_registry(value),
                    Err(e) => Some(Err(Error::Thrown {
                        class: e.class(),
                        message: e.message(),
                        runtime: false,
                    })),
                },
            )),
            None => Box::new(iter::empty()),
        },
        _ => Box::new(iter::empty()),
    }
}

/// `new ChainIconRegistry($registries)`: the iterable is read on each
/// `get()`, as PHP iterates it.
#[expect(clippy::unnecessary_wraps, reason = "a class constructor")]
fn new_chain_icon_registry(arguments: &PhpArray) -> DiResult<Value> {
    let iterable = argument(arguments, 0, "registries").unwrap_or_default();
    Ok(Value::Object(new_object(IconRegistryObject {
        registry: Registry::Chain(ChainIconRegistry::from_iterable(Box::new(move || {
            registries(&iterable)
        }))),
    })))
}

/// `new CacheIconRegistry($inner, $cache)`.
#[expect(
    clippy::disallowed_types,
    reason = "an IconCacheWarmer service shares the registry, as PHP shares objects"
)]
fn new_cache_icon_registry(arguments: &PhpArray) -> DiResult<Value> {
    let inner = object_argument(
        arguments,
        CACHE_ICON_REGISTRY,
        0,
        "inner",
        ICON_REGISTRY_INTERFACE,
    )?;
    let cache = object_argument(
        arguments,
        CACHE_ICON_REGISTRY,
        1,
        "cache",
        "Symfony\\Contracts\\Cache\\CacheInterface",
    )?;
    let Some(pool) = ServicePool::of(&cache) else {
        return Err(DiError::logic(format!(
            "The Rust CacheIconRegistry takes a PhpFilesAdapter pool, {} given.",
            cache.class()
        )));
    };
    Ok(Value::Object(new_object(IconRegistryObject {
        registry: Registry::Cache(Arc::new(CacheIconRegistry::new(
            ServiceRegistry(inner),
            pool,
        ))),
    })))
}

/// `new IconRenderer($registry, $defaultIconAttributes, $iconAliases,
/// $iconSetsAttributes, $iconSuffixAttributes)`.
fn new_icon_renderer(arguments: &PhpArray) -> DiResult<Value> {
    let registry = object_argument(
        arguments,
        ICON_RENDERER,
        0,
        "registry",
        ICON_REGISTRY_INTERFACE,
    )?;
    let options = IconRendererOptions {
        default_icon_attributes: array_argument(arguments, 1, "defaultIconAttributes"),
        icon_aliases: array_argument(arguments, 2, "iconAliases"),
        icon_sets_attributes: array_argument(arguments, 3, "iconSetsAttributes"),
        icon_suffix_attributes: array_argument(arguments, 4, "iconSuffixAttributes"),
    };
    Ok(Value::Object(new_object(IconRendererObject(
        IconRenderer::new(Box::new(ServiceRegistry(registry)), options),
    ))))
}

/// A finder the container gives: an [`IconFinderObject`], or another
/// object with an `icons()` method that returns an array or a
/// `Traversable` of names.
pub struct ServiceFinder(Object);

impl ServiceFinder {
    /// The finder service `finder`.
    pub(super) const fn new(finder: Object) -> Self {
        Self(finder)
    }
}

impl fmt::Debug for ServiceFinder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ServiceFinder({})", self.0.class())
    }
}

impl IconFinderInterface for ServiceFinder {
    fn icons(&self) -> IconNames<'_> {
        if let Some(finder) = self.0.downcast_ref::<IconFinderObject>() {
            return finder.0.icons();
        }
        let names = match self.0.call_method("icons", &[]) {
            Some(Ok(Value::Array(names))) => names
                .values()
                .map(|name| Ok(text(name)))
                .collect::<Vec<_>>(),
            Some(Ok(Value::Object(names))) => match names.call_method("getIterator", &[]) {
                Some(Ok(Value::Array(names))) => {
                    names.values().map(|name| Ok(text(name))).collect()
                }
                _ => vec![Err(Error::Thrown {
                    class: "TypeError".to_owned(),
                    message: format!(
                        "{}::icons(): Return value must be of type iterable, {} returned",
                        self.0.class(),
                        names.class()
                    ),
                    runtime: false,
                })],
            },
            Some(Ok(other)) => vec![Err(Error::Thrown {
                class: "TypeError".to_owned(),
                message: format!(
                    "{}::icons(): Return value must be of type iterable, {} returned",
                    self.0.class(),
                    other.debug_type()
                ),
                runtime: false,
            })],
            Some(Err(e)) => vec![Err(from_thrown(&e))],
            None => vec![Err(Error::Thrown {
                class: "Error".to_owned(),
                message: format!("Call to undefined method {}::icons()", self.0.class()),
                runtime: false,
            })],
        };
        Box::new(names.into_iter())
    }
}

/// The `ChainIconFinder` service.
pub struct IconFinderObject(ChainIconFinder);

impl fmt::Debug for IconFinderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(CHAIN_ICON_FINDER)
    }
}

impl PhpObject for IconFinderObject {
    fn class(&self) -> &str {
        CHAIN_ICON_FINDER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [CHAIN_ICON_FINDER, ICON_FINDER_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        vec!["icons".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("icons") {
            return None;
        }
        let mut names = PhpArray::new();
        for icon in self.0.icons() {
            match icon {
                // a fresh list has room for the next element
                Ok(name) => {
                    let _ = names.push(Value::from(name));
                }
                Err(e) => return Some(Err(thrown(&e))),
            }
        }
        Some(Ok(Value::Array(names)))
    }
}

/// The `IconCacheWarmer` services.
#[expect(
    clippy::disallowed_types,
    reason = "the warmer shares its CacheIconRegistry service, as PHP shares objects"
)]
pub struct IconCacheWarmerObject(
    IconCacheWarmer<ServiceRegistry, ServicePool, ServiceFinder, Arc<ServiceCacheIconRegistry>>,
);

impl fmt::Debug for IconCacheWarmerObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(ICON_CACHE_WARMER)
    }
}

impl IconCacheWarmerObject {
    /// The warmer.
    #[expect(
        clippy::disallowed_types,
        reason = "the warmer shares its CacheIconRegistry service, as PHP shares objects"
    )]
    #[must_use]
    pub const fn warmer(
        &self,
    ) -> &IconCacheWarmer<ServiceRegistry, ServicePool, ServiceFinder, Arc<ServiceCacheIconRegistry>>
    {
        &self.0
    }
}

impl PhpObject for IconCacheWarmerObject {
    fn class(&self) -> &str {
        ICON_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            ICON_CACHE_WARMER,
            CACHE_WARMER_INTERFACE,
            WARMABLE_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["warm", "isOptional", "warmUp"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "isoptional" => Ok(Value::Bool(self.0.is_optional())),
            "warmup" => {
                let cache_dir = arguments.first().map_or_default(text);
                let build_dir = arguments.get(1).filter(|v| !v.is_null()).map(text);
                let files = self.0.warm_up(&cache_dir, build_dir.as_deref());
                Ok(Value::Array(PhpArray::list(
                    files.into_iter().map(Value::from),
                )))
            }
            "warm" => {
                let callback = |i: usize| match arguments.get(i) {
                    Some(Value::Object(callback)) => Some(callback.clone()),
                    _ => None,
                };
                let (on_success, on_failure) = (callback(0), callback(1));
                self.0
                    .warm(
                        |name, icon| {
                            if let Some(callback) = &on_success {
                                // the callback's own failure is not the warmer's
                                let _ = callback.call_method(
                                    "__invoke",
                                    &[Value::from(name), Value::Object(new_object(icon.clone()))],
                                );
                            }
                        },
                        |name, e| {
                            if let Some(callback) = &on_failure {
                                let _ = callback.call_method(
                                    "__invoke",
                                    &[Value::from(name), Value::from(e.message())],
                                );
                            }
                        },
                    )
                    .map(|()| Value::Null)
                    .map_err(|e| thrown(&e))
            }
            _ => return None,
        })
    }
}

/// The finders of an `iterable` argument (a `tagged_iterator`'s
/// `RewindableGenerator`, or an array).
fn finders(iterable: &Value) -> Result<Vec<Box<dyn IconFinderInterface>>, Error> {
    Ok(objects(iterable)?
        .into_iter()
        .map(|object| Box::new(ServiceFinder(object)) as Box<dyn IconFinderInterface>)
        .collect())
}

/// `new ChainIconFinder($finders)`: the iterable is read on each
/// `icons()`, as PHP iterates it.
#[expect(clippy::unnecessary_wraps, reason = "a class constructor")]
fn new_chain_icon_finder(arguments: &PhpArray) -> DiResult<Value> {
    let iterable = argument(arguments, 0, "finders").unwrap_or_default();
    Ok(Value::Object(new_object(IconFinderObject(
        ChainIconFinder::from_iterable(Box::new(move || finders(&iterable))),
    ))))
}

/// `new IconCacheWarmer($registry, $icons, $iconifyOnDemand, $localIcons)`.
fn new_icon_cache_warmer(arguments: &PhpArray) -> DiResult<Value> {
    let registry = object_argument(
        arguments,
        ICON_CACHE_WARMER,
        0,
        "registry",
        CACHE_ICON_REGISTRY,
    )?;
    let Some(Registry::Cache(cache_registry)) = registry
        .downcast_ref::<IconRegistryObject>()
        .map(|r| &r.registry)
    else {
        return Err(type_error(
            ICON_CACHE_WARMER,
            0,
            "registry",
            CACHE_ICON_REGISTRY,
            &Value::Object(registry),
        ));
    };
    let icons = object_argument(
        arguments,
        ICON_CACHE_WARMER,
        1,
        "icons",
        ICON_FINDER_INTERFACE,
    )?;
    let mut warmer = IconCacheWarmer::new(cache_registry.clone(), ServiceFinder(icons));
    let iconify_on_demand = argument(arguments, 2, "iconifyOnDemand").unwrap_or_default();
    if !iconify_on_demand.is_null() {
        let Some(iconify_on_demand) = SharedPrefetch::of(&iconify_on_demand) else {
            return Err(type_error(
                ICON_CACHE_WARMER,
                2,
                "iconifyOnDemand",
                &format!("?{ICONIFY_ON_DEMAND_REGISTRY}"),
                &iconify_on_demand,
            ));
        };
        let local_icons = argument(arguments, 3, "localIcons").unwrap_or_default();
        let local_registry = local_icons
            .as_object()
            .and_then(|object| object.downcast_ref::<IconRegistryObject>())
            .and_then(IconRegistryObject::local_svg)
            .cloned();
        if local_registry.is_none() && !local_icons.is_null() {
            return Err(type_error(
                ICON_CACHE_WARMER,
                3,
                "localIcons",
                &format!("?{LOCAL_SVG_ICON_REGISTRY}"),
                &local_icons,
            ));
        }
        warmer = warmer.with_prefetch(Box::new(iconify_on_demand), local_registry);
    }
    Ok(Value::Object(new_object(IconCacheWarmerObject(warmer))))
}

/// A warmer the container gives: an [`IconCacheWarmerObject`].
pub struct ServiceWarmer(Object);

impl WarmIcons for ServiceWarmer {
    fn warm(
        &self,
        on_success: &mut dyn FnMut(&str, &Icon),
        on_failure: &mut dyn FnMut(&str, &Error),
    ) -> Result<(), Error> {
        // the constructor checked the class
        self.0.downcast_ref::<IconCacheWarmerObject>().map_or_else(
            || {
                Err(Error::Runtime(format!(
                    "{} is not an icon cache warmer.",
                    self.0.class()
                )))
            },
            |warmer| warmer.0.warm(on_success, on_failure),
        )
    }
}

/// `new WarmCacheCommand($warmer)`.
fn new_warm_cache_command(arguments: &PhpArray) -> DiResult<Value> {
    let warmer = object_argument(
        arguments,
        WARM_CACHE_COMMAND,
        0,
        "warmer",
        ICON_CACHE_WARMER,
    )?;
    if warmer.downcast_ref::<IconCacheWarmerObject>().is_none() {
        return Err(type_error(
            WARM_CACHE_COMMAND,
            0,
            "warmer",
            ICON_CACHE_WARMER,
            &Value::Object(warmer),
        ));
    }
    let command = WarmCacheCommand::command(Box::new(ServiceWarmer(warmer)))
        .map_err(|e| DiError::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
    Ok(SharedCommand::new(command).to_value())
}

/// A class's Rust constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Gives the package's service classes their Rust constructors (the
/// metadata the registry already has, recorded from PHP, is kept), and
/// declares how `VarExporter` exports an [`Icon`] (a cached icon).
pub fn register_classes(registry: &mut ClassRegistry) {
    icon::register_serialization();
    let constructors: [(&str, Constructor); 8] = [
        (ICON_FACTORY, |_| {
            Ok(Value::Object(new_object(IconFactoryObject)))
        }),
        (LOCAL_SVG_ICON_REGISTRY, new_local_svg_icon_registry),
        (CHAIN_ICON_REGISTRY, new_chain_icon_registry),
        (CACHE_ICON_REGISTRY, new_cache_icon_registry),
        (ICON_RENDERER, new_icon_renderer),
        (CHAIN_ICON_FINDER, new_chain_icon_finder),
        (ICON_CACHE_WARMER, new_icon_cache_warmer),
        (WARM_CACHE_COMMAND, new_warm_cache_command),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
    super::twig_services::register_classes(registry);
    super::iconify_services::register_classes(registry);
}
