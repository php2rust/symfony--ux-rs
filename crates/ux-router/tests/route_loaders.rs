//! tests/Fixtures: the route loaders of `EntityRoutesAppKernel`
//! (`EntityRoutesLoader`, with the `EntityMetadataRegistry` it shares with
//! `EntityMetadataCacheWarmer`) and of `UnreachableDatabaseAppKernel`
//! (`UnreachableDatabaseLoader`).
//!
//! Upstream: symfony/ux-router tests/Fixtures/EntityRoutesLoader.php

#![expect(
    clippy::disallowed_types,
    reason = "a loader is shared (Arc), as PHP shares objects"
)]

use std::result::Result as StdResult;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

use php_value::value::new_object;
use php_value::{Object, PhpArray, PhpObject, Thrown, Value, php_array};
use symfony_config::loader::{Loader, LoaderInterface, LoaderObject, LoaderResolverInterface};
use symfony_config::{Class, Error as ConfigError};
use symfony_dependency_injection::Reference;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE};
use symfony_routing::route::Route;
use symfony_routing::route_collection::{RouteCollection, RouteCollectionObject};

/// `EntityMetadataRegistry::class`.
const REGISTRY: &str = "Symfony\\UX\\Router\\Tests\\Fixtures\\EntityMetadataRegistry";
/// `EntityRoutesLoader::class`.
const ENTITY_LOADER: &str = "Symfony\\UX\\Router\\Tests\\Fixtures\\EntityRoutesLoader";
/// `EntityMetadataCacheWarmer::class`.
const ENTITY_WARMER: &str = "Symfony\\UX\\Router\\Tests\\Fixtures\\EntityMetadataCacheWarmer";
/// `UnreachableDatabaseLoader::class`.
const DATABASE_LOADER: &str = "Symfony\\UX\\Router\\Tests\\Fixtures\\UnreachableDatabaseLoader";

/// `final class EntityMetadataRegistry`: whether it is loaded.
#[derive(Debug, Default)]
struct EntityMetadataRegistry(AtomicBool);

impl PhpObject for EntityMetadataRegistry {
    fn class(&self) -> &str {
        REGISTRY
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The registry an argument of a fixture is.
fn registry_of(object: &Object) -> &EntityMetadataRegistry {
    object
        .downcast_ref::<EntityMetadataRegistry>()
        .expect("the registry")
}

/// The first constructor argument, the registry.
fn registry_argument(arguments: &PhpArray) -> Object {
    arguments
        .values()
        .next()
        .and_then(Value::as_object)
        .cloned()
        .expect("the registry")
}

/// `final class EntityMetadataCacheWarmer implements CacheWarmerInterface`.
#[derive(Debug)]
struct EntityMetadataCacheWarmer(Object);

impl PhpObject for EntityMetadataCacheWarmer {
    fn class(&self) -> &str {
        ENTITY_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [ENTITY_WARMER, CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE].contains(&class)
    }

    fn methods(&self) -> Vec<String> {
        ["isOptional", "warmUp"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<StdResult<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "isoptional" => Some(Ok(Value::Bool(true))),
            "warmup" => Some(if registry_of(&self.0).0.swap(true, Ordering::SeqCst) {
                Err(Thrown::new(
                    "LogicException",
                    "The entity metadata must be loaded by this cache warmer first.",
                    0,
                ))
            } else {
                Ok(Value::Array(PhpArray::new()))
            }),
            _ => None,
        }
    }
}

/// Which routes a kernel loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Routes {
    /// `tests/Fixtures/routes.php`.
    File,
    /// `EntityRoutesAppKernel`: `EntityRoutesLoader`'s.
    Entity,
    /// `UnreachableDatabaseAppKernel`: `UnreachableDatabaseLoader` throws.
    Database,
}

/// `EntityRoutesLoader` (with its registry) or `UnreachableDatabaseLoader`.
struct RoutesLoader {
    registry: Option<Object>,
    loader: Loader,
}

impl RoutesLoader {
    /// The loader as a PHP object.
    fn value(registry: Option<Object>) -> Value {
        LoaderObject::value(Arc::new_cyclic(|this: &Weak<Self>| Self {
            registry,
            loader: Loader::new(None, this.clone()),
        }))
    }
}

impl LoaderInterface for RoutesLoader {
    fn class(&self) -> &str {
        if self.registry.is_some() {
            ENTITY_LOADER
        } else {
            DATABASE_LOADER
        }
    }

    fn load(&self, _resource: &Value, _type: Option<&[u8]>) -> StdResult<Value, ConfigError> {
        let Some(registry) = &self.registry else {
            return Err(ConfigError::new(
                Class::Runtime,
                "The database is not reachable.",
            ));
        };
        registry_of(registry).0.store(true, Ordering::SeqCst);

        let mut routes = RouteCollection::new();
        routes.add("app_entity", Route::new("/entity").unwrap(), 0);
        Ok(RouteCollectionObject::new(routes).to_value())
    }

    fn supports(&self, _resource: &Value, r#type: Option<&[u8]>) -> bool {
        r#type
            == Some(if self.registry.is_some() {
                b"entity"
            } else {
                b"database"
            })
    }

    fn get_resolver(&self) -> StdResult<Arc<dyn LoaderResolverInterface>, ConfigError> {
        self.loader.get_resolver()
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        self.loader.set_resolver(resolver);
    }
}

/// Declares the fixture classes.
pub fn register_classes(registry: &mut ClassRegistry) {
    let loader = "Symfony\\Component\\Config\\Loader\\Loader";
    registry
        .add_class(ClassMetadata::class(REGISTRY).with_constructor(|_| {
            Ok(Value::Object(new_object(EntityMetadataRegistry::default())))
        }));
    registry.add_class(
        ClassMetadata::class(ENTITY_LOADER)
            .with_parent(loader)
            .with_constructor(|arguments| {
                Ok(RoutesLoader::value(Some(registry_argument(arguments))))
            }),
    );
    registry.add_class(
        ClassMetadata::class(ENTITY_WARMER)
            .with_interfaces(&[CACHE_WARMER_INTERFACE])
            .with_constructor(|arguments| {
                Ok(Value::Object(new_object(EntityMetadataCacheWarmer(
                    registry_argument(arguments),
                ))))
            }),
    );
    registry.add_class(
        ClassMetadata::class(DATABASE_LOADER)
            .with_parent(loader)
            .with_constructor(|_| Ok(RoutesLoader::value(None))),
    );
}

/// The closure the kernel's `registerContainerConfiguration()` adds.
pub fn configure(container: &mut ContainerBuilder, routes: Routes) -> Result<()> {
    let name = match routes {
        Routes::File => return Ok(()),
        Routes::Entity => "entity",
        Routes::Database => "database",
    };
    container.load_from_extension(
        "framework",
        Some(php_array!["router" => php_array!["resource" => name, "type" => name]]),
    )?;

    if routes == Routes::Database {
        container
            .register("unreachable_database_loader", Some(DATABASE_LOADER))?
            .add_tag("routing.loader", PhpArray::new());
        return Ok(());
    }

    container.register("entity_metadata_registry", Some(REGISTRY))?;
    container
        .register("entity_routes_loader", Some(ENTITY_LOADER))?
        .add_argument(Reference::new("entity_metadata_registry"))
        .add_tag("routing.loader", PhpArray::new());
    container
        .register("entity_metadata_cache_warmer", Some(ENTITY_WARMER))?
        .add_argument(Reference::new("entity_metadata_registry"))
        .add_tag("kernel.cache_warmer", php_array!["priority" => 1000]);
    Ok(())
}
