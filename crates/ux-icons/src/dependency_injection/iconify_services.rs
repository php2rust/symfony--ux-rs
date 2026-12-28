//! The constructors of the package's Iconify services, for a booted
//! container.
//!
//! The services: `.ux_icons.iconify` (`Iconify`, over the `.ux_icons.cache`
//! pool and the `http_client` service, or `HttpClient::create()` without
//! one), `.ux_icons.iconify_on_demand_registry`
//! (`IconifyOnDemandRegistry`) and the commands `ux:icons:import`,
//! `ux:icons:lock` and `ux:icons:search`.
//!
//! The `Iconify` service is shared by the commands that hold it. The
//! on-demand registry owns its `Iconify` (the Rust registry is generic
//! over it), made from the same pool, endpoint and HTTP client as the
//! service: only the list of icon sets it keeps in memory is its own,
//! and the pool caches that list for both.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects"
)]

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use php_value::value::new_object;
use php_value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_console::application::SharedCommand;
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_http_client::dependency_injection::services::{HttpClientObject, SharedClient};

use super::service_objects::{
    ICON_FACTORY, ICON_FINDER_INTERFACE, ICON_REGISTRY_INTERFACE, IconFactoryObject,
    IconRegistryObject, LOCAL_SVG_ICON_REGISTRY, ServiceFinder, ServicePool, argument,
    object_argument, text, thrown,
};
use crate::command::import_icon_command::{CLASS as IMPORT_ICON_COMMAND, ImportIconCommand};
use crate::command::lock_icons_command::{CLASS as LOCK_ICONS_COMMAND, LockIconsCommand};
use crate::command::search_icon_command::{CLASS as SEARCH_ICON_COMMAND, SearchIconCommand};
use crate::exception::Error;
use crate::icon::Icon;
use crate::icon_factory::IconFactory;
use crate::icon_registry_interface::IconRegistryInterface;
use crate::iconify::{Iconify, IconifyInterface};
use crate::registry::iconify_on_demand_registry::{IconifyOnDemandRegistry, PrefetchIcons};
use crate::registry::local_svg_icon_registry::LocalSvgIconRegistry;

/// `Symfony\UX\Icons\Iconify`.
pub const ICONIFY: &str = "Symfony\\UX\\Icons\\Iconify";
/// `Symfony\UX\Icons\Registry\IconifyOnDemandRegistry`.
pub const ICONIFY_ON_DEMAND_REGISTRY: &str =
    "Symfony\\UX\\Icons\\Registry\\IconifyOnDemandRegistry";
/// `Symfony\Contracts\Cache\CacheInterface`.
const CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\CacheInterface";

/// The `Iconify` of the container's services.
pub type ServiceIconify = Iconify<ServicePool, SharedClient>;

/// What an `Iconify` is made from.
struct IconifyParts {
    cache: Object,
    endpoint: String,
    http_client: Option<SharedClient>,
}

impl IconifyParts {
    /// A new `Iconify` on these parts.
    fn iconify(&self) -> DiResult<ServiceIconify> {
        let pool = ServicePool::of(&self.cache).ok_or_else(|| {
            DiError::logic(format!(
                "The Rust Iconify takes a PhpFilesAdapter pool, {} given.",
                self.cache.class()
            ))
        })?;
        Ok(Iconify::new(
            pool,
            IconFactory,
            &self.endpoint,
            self.http_client.clone(),
            None,
        ))
    }
}

/// The `.ux_icons.iconify` service.
pub struct IconifyObject {
    parts: IconifyParts,
    iconify: Arc<ServiceIconify>,
}

impl fmt::Debug for IconifyObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IconifyObject")
            .field("endpoint", &self.parts.endpoint)
            .finish_non_exhaustive()
    }
}

impl IconifyObject {
    /// The shared `Iconify`.
    #[must_use]
    pub fn iconify(&self) -> Arc<ServiceIconify> {
        Arc::clone(&self.iconify)
    }
}

impl PhpObject for IconifyObject {
    fn class(&self) -> &str {
        ICONIFY
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The shared `Iconify` of a command.
struct SharedIconify(Arc<ServiceIconify>);

impl IconifyInterface for SharedIconify {
    fn metadata_for(&self, prefix: &str) -> Result<Value, Error> {
        self.0.metadata_for(prefix)
    }

    fn fetch_icon(&self, prefix: &str, name: &str) -> Result<Icon, Error> {
        self.0.fetch_icon(prefix, name)
    }

    fn fetch_icons(&self, prefix: &str, names: &[&str]) -> Result<Vec<(String, Icon)>, Error> {
        self.0.fetch_icons(prefix, names)
    }

    fn has_icon_set(&self, prefix: &str) -> Result<bool, Error> {
        self.0.has_icon_set(prefix)
    }

    fn get_icon_sets(&self) -> Result<PhpArray, Error> {
        self.0.get_icon_sets()
    }

    fn search_icons(&self, prefix: &str, query: &str) -> Result<PhpArray, Error> {
        self.0.search_icons(prefix, query)
    }

    fn prefetch_icon(&self, prefix: &str, name: &str) -> Result<(), Error> {
        self.0.prefetch_icon(prefix, name)
    }

    fn chunk(&self, prefix: &str, names: &[&str]) -> Vec<Result<Vec<String>, Error>> {
        IconifyInterface::chunk(&*self.0, prefix, names)
    }
}

/// The `.ux_icons.iconify_on_demand_registry` service.
pub struct IconifyOnDemandRegistryObject(IconifyOnDemandRegistry<ServicePool, SharedClient>);

impl fmt::Debug for IconifyOnDemandRegistryObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(ICONIFY_ON_DEMAND_REGISTRY)
    }
}

impl IconRegistryInterface for IconifyOnDemandRegistryObject {
    fn get(&self, name: &str) -> Result<Icon, Error> {
        self.0.get(name)
    }
}

/// The [`IconifyOnDemandRegistryObject`] service that a warmer prefetches
/// with.
pub(super) struct SharedPrefetch(Object);

impl SharedPrefetch {
    /// `value`, when it is an `IconifyOnDemandRegistry`.
    pub(super) fn of(value: &Value) -> Option<Self> {
        value
            .as_object()
            .filter(|object| {
                object
                    .downcast_ref::<IconifyOnDemandRegistryObject>()
                    .is_some()
            })
            .map(|object| Self(object.clone()))
    }
}

impl PrefetchIcons for SharedPrefetch {
    fn prefetch(&self, names: &[String]) -> Result<(), Error> {
        self.0
            .downcast_ref::<IconifyOnDemandRegistryObject>()
            .map_or(Ok(()), |registry| registry.0.prefetch(names))
    }
}

impl PhpObject for IconifyOnDemandRegistryObject {
    fn class(&self) -> &str {
        ICONIFY_ON_DEMAND_REGISTRY
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(ICONIFY_ON_DEMAND_REGISTRY)
            || class.eq_ignore_ascii_case(ICON_REGISTRY_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        vec!["get".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("get").then(|| {
            self.get(&arguments.first().map_or_default(text))
                .map(|icon| Value::Object(new_object(icon)))
                .map_err(|e| thrown(&e))
        })
    }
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

/// A console error out of a command's constructor.
fn console_error(error: &symfony_console::ConsoleError) -> DiError {
    DiError::new(ErrorKind::Other(error.class().to_owned()), error.message())
}

/// `new Iconify($cache, $iconFactory, $endpoint, $httpClient)`.
fn new_iconify(arguments: &PhpArray) -> DiResult<Value> {
    let cache = object_argument(arguments, ICONIFY, 0, "cache", CACHE_INTERFACE)?;
    let factory = object_argument(arguments, ICONIFY, 1, "iconFactory", ICON_FACTORY)?;
    if factory.downcast_ref::<IconFactoryObject>().is_none() {
        return Err(type_error(
            ICONIFY,
            1,
            "iconFactory",
            ICON_FACTORY,
            &Value::Object(factory),
        ));
    }
    let endpoint = argument(arguments, 2, "endpoint").map_or_default(|v| text(&v));
    let http_client = match argument(arguments, 3, "httpClient") {
        None | Some(Value::Null) => None,
        Some(value) => Some(HttpClientObject::of(&value).ok_or_else(|| {
            type_error(
                ICONIFY,
                3,
                "httpClient",
                "?Symfony\\Contracts\\HttpClient\\HttpClientInterface",
                &value,
            )
        })?),
    };
    let parts = IconifyParts {
        cache,
        endpoint,
        http_client,
    };
    let iconify = Arc::new(parts.iconify()?);
    Ok(Value::Object(new_object(IconifyObject { parts, iconify })))
}

/// The `Iconify` service of an argument.
fn iconify_argument<'a>(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    object: Option<&'a Object>,
) -> DiResult<&'a IconifyObject> {
    object
        .and_then(|object| object.downcast_ref::<IconifyObject>())
        .ok_or_else(|| {
            type_error(
                class,
                position,
                "iconify",
                ICONIFY,
                &argument(arguments, position, "iconify").unwrap_or_default(),
            )
        })
}

/// The object argument at `position`, if it is one.
fn object_at(arguments: &PhpArray, position: i64, name: &str) -> Option<Object> {
    match argument(arguments, position, name) {
        Some(Value::Object(object)) => Some(object),
        _ => None,
    }
}

/// The `LocalSvgIconRegistry` service of an argument.
fn local_registry_argument(
    arguments: &PhpArray,
    class: &str,
    position: i64,
) -> DiResult<Arc<LocalSvgIconRegistry>> {
    let registry = object_argument(
        arguments,
        class,
        position,
        "registry",
        LOCAL_SVG_ICON_REGISTRY,
    )?;
    registry
        .downcast_ref::<IconRegistryObject>()
        .and_then(IconRegistryObject::local_svg)
        .map(|registry| Arc::new(registry.clone()))
        .ok_or_else(|| {
            type_error(
                class,
                position,
                "registry",
                LOCAL_SVG_ICON_REGISTRY,
                &Value::Object(registry),
            )
        })
}

/// `new IconifyOnDemandRegistry($iconify, $prefixAliases)`.
fn new_iconify_on_demand_registry(arguments: &PhpArray) -> DiResult<Value> {
    let object = object_at(arguments, 0, "iconify");
    let iconify = iconify_argument(arguments, ICONIFY_ON_DEMAND_REGISTRY, 0, object.as_ref())?;
    let prefix_aliases: HashMap<String, String> = match argument(arguments, 1, "prefixAliases") {
        Some(Value::Array(aliases)) => aliases
            .iter()
            .map(|(prefix, alias)| (text(&prefix.to_value()), text(alias)))
            .collect(),
        _ => HashMap::new(),
    };
    Ok(Value::Object(new_object(IconifyOnDemandRegistryObject(
        IconifyOnDemandRegistry::new(iconify.parts.iconify()?, prefix_aliases),
    ))))
}

/// `new ImportIconCommand($iconify, $registry)`.
fn new_import_icon_command(arguments: &PhpArray) -> DiResult<Value> {
    let object = object_at(arguments, 0, "iconify");
    let iconify = iconify_argument(arguments, IMPORT_ICON_COMMAND, 0, object.as_ref())?;
    let registry = local_registry_argument(arguments, IMPORT_ICON_COMMAND, 1)?;
    let command = ImportIconCommand::command(Box::new(SharedIconify(iconify.iconify())), registry)
        .map_err(|e| console_error(&e))?;
    Ok(SharedCommand::new(command).to_value())
}

/// `new LockIconsCommand($iconify, $registry, $iconFinder, $iconAliases,
/// $iconSetAliases)`.
fn new_lock_icons_command(arguments: &PhpArray) -> DiResult<Value> {
    let object = object_at(arguments, 0, "iconify");
    let iconify = iconify_argument(arguments, LOCK_ICONS_COMMAND, 0, object.as_ref())?;
    let registry = local_registry_argument(arguments, LOCK_ICONS_COMMAND, 1)?;
    let finder = object_argument(
        arguments,
        LOCK_ICONS_COMMAND,
        2,
        "iconFinder",
        ICON_FINDER_INTERFACE,
    )?;
    let array = |position, name| match argument(arguments, position, name) {
        Some(Value::Array(array)) => array,
        _ => PhpArray::new(),
    };
    let command = LockIconsCommand::command(
        Box::new(SharedIconify(iconify.iconify())),
        registry,
        Box::new(ServiceFinder::new(finder)),
        array(3, "iconAliases"),
        array(4, "iconSetAliases"),
    )
    .map_err(|e| console_error(&e))?;
    Ok(SharedCommand::new(command).to_value())
}

/// `new SearchIconCommand($iconify)`.
fn new_search_icon_command(arguments: &PhpArray) -> DiResult<Value> {
    let object = object_at(arguments, 0, "iconify");
    let iconify = iconify_argument(arguments, SEARCH_ICON_COMMAND, 0, object.as_ref())?;
    let command = SearchIconCommand::command(Box::new(SharedIconify(iconify.iconify())))
        .map_err(|e| console_error(&e))?;
    Ok(SharedCommand::new(command).to_value())
}

/// A class's Rust constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Gives the Iconify services and commands their Rust constructors.
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 5] = [
        (ICONIFY, new_iconify),
        (ICONIFY_ON_DEMAND_REGISTRY, new_iconify_on_demand_registry),
        (IMPORT_ICON_COMMAND, new_import_icon_command),
        (LOCK_ICONS_COMMAND, new_lock_icons_command),
        (SEARCH_ICON_COMMAND, new_search_icon_command),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
