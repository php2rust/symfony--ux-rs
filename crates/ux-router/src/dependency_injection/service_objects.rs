//! The constructors of the bundle's run-time services (those of
//! `config/services.php` and the refresh listener).
//!
//! Each service is a PHP object value that holds its Rust port, with the
//! methods the container and the kernel call on it (`isOptional()` and
//! `warmUp()` of the cache warmer, `__invoke()` of the listener).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::reflection::engine::call;
use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use symfony_console::application::SharedCommand;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::config::run_time::ConfigCacheFactoryObject;
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind, Result as DiResult};
use symfony_filesystem::Filesystem;
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE};
use symfony_routing::route_collection::{RouteCollection, RouteCollectionObject};

use crate::cache_warmer::dump_directory_cache_warmer::{
    CLASS as DUMP_DIRECTORY_CACHE_WARMER, DumpDirectoryCacheWarmer,
};
use crate::cache_warmer::routes_cache_warmer::{
    CLASS as ROUTES_CACHE_WARMER, DumpOptions, RouteCollectionSource, RoutesCacheWarmer, WarmUp,
};
use crate::command::warm_cache_command::{CLASS as WARM_CACHE_COMMAND, WarmCacheCommand};
use crate::error::Error;
use crate::event_listener::refresh_routes_listener::{
    CLASS as REFRESH_ROUTES_LISTENER, RefreshRoutesListener,
};
use crate::route_normalizer::{CLASS as ROUTE_NORMALIZER, RouteNormalizer};
use crate::routes_dumper::{CLASS as ROUTES_DUMPER, RoutesDumper};
use crate::type_script_route_printer::{
    CLASS as TYPE_SCRIPT_ROUTE_PRINTER, TypeScriptRoutePrinter,
};

/// `RouterInterface::class`.
const ROUTER_INTERFACE: &str = "Symfony\\Component\\Routing\\RouterInterface";
/// `ConfigCacheFactoryInterface::class`.
const CONFIG_CACHE_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\Config\\ConfigCacheFactoryInterface";
/// `Filesystem::class`.
const FILESYSTEM: &str = "Symfony\\Component\\Filesystem\\Filesystem";

/// A service without methods of its own: its class.
#[derive(Debug)]
pub struct ServiceObject {
    class: &'static str,
}

impl PhpObject for ServiceObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.class
            .eq_ignore_ascii_case(class.trim_start_matches('\\'))
    }
}

/// The `ux.router.routes_dumper` service.
#[derive(Debug)]
pub struct RoutesDumperObject(Arc<RoutesDumper>);

impl PhpObject for RoutesDumperObject {
    fn class(&self) -> &str {
        ROUTES_DUMPER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        ROUTES_DUMPER.eq_ignore_ascii_case(class.trim_start_matches('\\'))
    }
}

/// A `RouterInterface` service: `getRouteCollection()` is called on the
/// PHP object.
struct RouterValue(Object);

impl RouteCollectionSource for RouterValue {
    fn route_collection(&self) -> Result<RouteCollection, Error> {
        let collection = call(&self.0, "getRouteCollection", &[]).map_err(|thrown| {
            Error::new(&thrown.class, thrown.message.to_string_lossy().into_owned())
        })?;
        RouteCollectionObject::of(&collection)
            .map(|collection| collection.lock().clone())
            .ok_or_else(|| {
                Error::new(
                    "TypeError",
                    format!(
                        "{ROUTER_INTERFACE}::getRouteCollection(): Return value must be of type Symfony\\Component\\Routing\\RouteCollection, {} returned",
                        collection.debug_type()
                    ),
                )
            })
    }
}

/// The `ux.router.cache_warmer.routes_cache_warmer` service.
#[derive(Debug)]
pub struct RoutesCacheWarmerObject(Arc<RoutesCacheWarmer>);

/// The warmer as the command holds it.
struct SharedWarmer(Arc<RoutesCacheWarmer>);

impl WarmUp for SharedWarmer {
    fn warm_up(&self, cache_dir: &str, build_dir: Option<&str>) -> Result<Vec<String>, Error> {
        self.0.warm_up(cache_dir, build_dir)
    }
}

/// The package's error as a thrown PHP exception.
fn thrown(error: &Error) -> Thrown {
    Thrown::new(error.class.clone(), error.message.clone(), 0)
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// A call of `isOptional()` or `warmUp($cacheDir, $buildDir)` on a cache
/// warmer.
fn call_warmer(
    name: &str,
    arguments: &[Value],
    is_optional: bool,
    warmer: &dyn WarmUp,
) -> Option<Result<Value, Thrown>> {
    Some(match name.to_ascii_lowercase().as_str() {
        "isoptional" => Ok(Value::Bool(is_optional)),
        "warmup" => {
            let cache_dir = arguments.first().map_or_default(text);
            let build_dir = arguments.get(1).filter(|v| !v.is_null()).map(text);
            warmer
                .warm_up(&cache_dir, build_dir.as_deref())
                .map(|files| Value::Array(PhpArray::list(files.into_iter().map(Value::from))))
                .map_err(|e| thrown(&e))
        }
        _ => return None,
    })
}

impl PhpObject for RoutesCacheWarmerObject {
    fn class(&self) -> &str {
        ROUTES_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            ROUTES_CACHE_WARMER,
            CACHE_WARMER_INTERFACE,
            WARMABLE_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["isOptional", "warmUp"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        call_warmer(name, arguments, self.0.is_optional(), &*self.0)
    }
}

/// The `ux.router.cache_warmer.dump_directory_cache_warmer` service.
#[derive(Debug)]
pub struct DumpDirectoryCacheWarmerObject(DumpDirectoryCacheWarmer);

impl PhpObject for DumpDirectoryCacheWarmerObject {
    fn class(&self) -> &str {
        DUMP_DIRECTORY_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            DUMP_DIRECTORY_CACHE_WARMER,
            CACHE_WARMER_INTERFACE,
            WARMABLE_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["isOptional", "warmUp"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        call_warmer(name, arguments, self.0.is_optional(), &self.0)
    }
}

/// The `ux.router.event_listener.refresh_routes` service.
#[derive(Debug)]
pub struct RefreshRoutesListenerObject(RefreshRoutesListener);

impl PhpObject for RefreshRoutesListenerObject {
    fn class(&self) -> &str {
        REFRESH_ROUTES_LISTENER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        REFRESH_ROUTES_LISTENER.eq_ignore_ascii_case(class.trim_start_matches('\\'))
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("__invoke") {
            return None;
        }
        let is_main_request = match arguments.first() {
            Some(Value::Object(event)) => match call(event, "isMainRequest", &[]) {
                Ok(value) => value.is_truthy(),
                Err(thrown) => return Some(Err(thrown)),
            },
            _ => false,
        };
        Some(
            self.0
                .invoke(is_main_request)
                .map(|()| Value::Null)
                .map_err(|e| thrown(&e)),
        )
    }
}

/// The argument at `position` or named `name`.
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
}

/// A `TypeError` for an argument of the wrong type.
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

/// An object constructor argument that is an instance of `expected`.
fn object_argument(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    name: &str,
    expected: &str,
) -> DiResult<Object> {
    match argument(arguments, position, name) {
        Some(Value::Object(object))
            if object.instance_of(expected) || object.class().eq_ignore_ascii_case(expected) =>
        {
            Ok(object)
        }
        other => Err(type_error(
            class,
            position,
            name,
            expected,
            &other.unwrap_or_default(),
        )),
    }
}

/// A `list<string>` constructor argument.
fn strings_argument(arguments: &PhpArray, position: i64, name: &str) -> Vec<String> {
    match argument(arguments, position, name) {
        Some(Value::Array(array)) => array.values().map(text).collect(),
        _ => Vec::new(),
    }
}

/// The `RoutesDumper` argument at `position`.
fn dumper_argument(
    arguments: &PhpArray,
    class: &str,
    position: i64,
) -> DiResult<Arc<RoutesDumper>> {
    let dumper = object_argument(arguments, class, position, "routesDumper", ROUTES_DUMPER)?;
    dumper
        .downcast_ref::<RoutesDumperObject>()
        .map(|d| Arc::clone(&d.0))
        .ok_or_else(|| {
            type_error(
                class,
                position,
                "routesDumper",
                ROUTES_DUMPER,
                &Value::Object(dumper.clone()),
            )
        })
}

/// The dump arguments `$dumpDir, $dumpTypeScript, $routesPatterns,
/// $defaultLocale`, from `position`.
fn dump_options(arguments: &PhpArray, position: i64) -> DumpOptions {
    DumpOptions {
        dump_dir: argument(arguments, position, "dumpDir").map_or_default(|v| text(&v)),
        dump_type_script: argument(arguments, position + 1, "dumpTypeScript")
            .is_some_and(|v| v.is_truthy()),
        routes_patterns: strings_argument(arguments, position + 2, "routesPatterns"),
        default_locale: argument(arguments, position + 3, "defaultLocale")
            .map_or_default(|v| text(&v)),
    }
}

/// `new RoutesDumper($routeNormalizer, $typeScriptRoutePrinter,
/// $filesystem)`: the normalizer, the printer and the filesystem have no
/// state, so the dumper makes its own.
fn new_routes_dumper(arguments: &PhpArray) -> DiResult<Value> {
    let checks = [
        (0, "routeNormalizer", ROUTE_NORMALIZER),
        (1, "typeScriptRoutePrinter", TYPE_SCRIPT_ROUTE_PRINTER),
        (2, "filesystem", FILESYSTEM),
    ];
    for (position, name, expected) in checks {
        object_argument(arguments, ROUTES_DUMPER, position, name, expected)?;
    }
    Ok(Value::Object(new_object(RoutesDumperObject(Arc::new(
        RoutesDumper::new(RouteNormalizer, TypeScriptRoutePrinter, Filesystem::new()),
    )))))
}

/// `new RoutesCacheWarmer($router, $routesDumper, $dumpDir,
/// $dumpTypeScript, $routesPatterns, $defaultLocale)`.
fn new_routes_cache_warmer(arguments: &PhpArray) -> DiResult<Value> {
    let router = object_argument(
        arguments,
        ROUTES_CACHE_WARMER,
        0,
        "router",
        ROUTER_INTERFACE,
    )?;
    let dumper = dumper_argument(arguments, ROUTES_CACHE_WARMER, 1)?;
    Ok(Value::Object(new_object(RoutesCacheWarmerObject(
        Arc::new(RoutesCacheWarmer::new(
            Arc::new(RouterValue(router)),
            dumper,
            dump_options(arguments, 2),
        )),
    ))))
}

/// `new DumpDirectoryCacheWarmer($filesystem, $dumpDir)`: the filesystem
/// has no state, so the warmer makes its own.
fn new_dump_directory_cache_warmer(arguments: &PhpArray) -> DiResult<Value> {
    object_argument(
        arguments,
        DUMP_DIRECTORY_CACHE_WARMER,
        0,
        "filesystem",
        FILESYSTEM,
    )?;
    let dump_dir = argument(arguments, 1, "dumpDir").map_or_default(|v| text(&v));
    Ok(Value::Object(new_object(DumpDirectoryCacheWarmerObject(
        DumpDirectoryCacheWarmer::new(Filesystem::new(), dump_dir),
    ))))
}

/// `new RefreshRoutesListener($router, $routesDumper,
/// $configCacheFactory, $cacheDir, $dumpDir, $dumpTypeScript,
/// $routesPatterns, $defaultLocale)`.
fn new_refresh_routes_listener(arguments: &PhpArray) -> DiResult<Value> {
    let router = object_argument(
        arguments,
        REFRESH_ROUTES_LISTENER,
        0,
        "router",
        ROUTER_INTERFACE,
    )?;
    let dumper = dumper_argument(arguments, REFRESH_ROUTES_LISTENER, 1)?;
    let factory = object_argument(
        arguments,
        REFRESH_ROUTES_LISTENER,
        2,
        "configCacheFactory",
        CONFIG_CACHE_FACTORY_INTERFACE,
    )?;
    let factory_value = Value::Object(factory);
    let Some(factory) = ConfigCacheFactoryObject::of(&factory_value) else {
        return Err(type_error(
            REFRESH_ROUTES_LISTENER,
            2,
            "configCacheFactory",
            CONFIG_CACHE_FACTORY_INTERFACE,
            &factory_value,
        ));
    };
    let cache_dir = argument(arguments, 3, "cacheDir").map_or_default(|v| text(&v));
    Ok(Value::Object(new_object(RefreshRoutesListenerObject(
        RefreshRoutesListener::new(
            Arc::new(RouterValue(router)),
            dumper,
            Arc::new(factory),
            &cache_dir,
            dump_options(arguments, 4),
        ),
    ))))
}

/// `new WarmCacheCommand($cacheWarmer, $cacheDir)`.
fn new_warm_cache_command(arguments: &PhpArray) -> DiResult<Value> {
    let warmer = object_argument(
        arguments,
        WARM_CACHE_COMMAND,
        0,
        "cacheWarmer",
        ROUTES_CACHE_WARMER,
    )?;
    let Some(warmer) = warmer
        .downcast_ref::<RoutesCacheWarmerObject>()
        .map(|w| Arc::clone(&w.0))
    else {
        return Err(type_error(
            WARM_CACHE_COMMAND,
            0,
            "cacheWarmer",
            ROUTES_CACHE_WARMER,
            &Value::Object(warmer),
        ));
    };
    let cache_dir = argument(arguments, 1, "cacheDir").map_or_default(|v| text(&v));
    let command = WarmCacheCommand::command(Box::new(SharedWarmer(warmer)), cache_dir)
        .map_err(|e| DiError::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
    Ok(SharedCommand::new(command).to_value())
}

/// A class's Rust constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Gives the package's service classes their Rust constructors (the
/// metadata the registry already has, recorded from PHP, is kept).
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 7] = [
        (ROUTE_NORMALIZER, |_| {
            Ok(Value::Object(new_object(ServiceObject {
                class: ROUTE_NORMALIZER,
            })))
        }),
        (TYPE_SCRIPT_ROUTE_PRINTER, |_| {
            Ok(Value::Object(new_object(ServiceObject {
                class: TYPE_SCRIPT_ROUTE_PRINTER,
            })))
        }),
        (ROUTES_DUMPER, new_routes_dumper),
        (ROUTES_CACHE_WARMER, new_routes_cache_warmer),
        (DUMP_DIRECTORY_CACHE_WARMER, new_dump_directory_cache_warmer),
        (REFRESH_ROUTES_LISTENER, new_refresh_routes_listener),
        (WARM_CACHE_COMMAND, new_warm_cache_command),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
