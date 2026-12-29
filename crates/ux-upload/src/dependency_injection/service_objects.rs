//! The services of `UXUploadBundle` as PHP objects, and the constructors
//! that the container calls.
//!
//! An application gives its own services with [`context_resolver_value`],
//! [`storage_value`] and [`filesystem_value`].
//!
//! Upstream: none

mod constructors;
mod upload_controller_class;

use std::result::Result as StdResult;
use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, Throwable, UndefinedMethod,
};
use symfony_form::dependency_injection::services::ServiceObject;
use symfony_routing::route_collection::RouteCollectionObject;

pub use self::constructors::register_classes;
pub use self::upload_controller_class::declare_controller_class;
use crate::event::UploadAssembledEvent;
use crate::event_listener::FileValidationListener;
use crate::event_listener::file_validation_listener::CLASS as FILE_VALIDATION_LISTENER;
use crate::exception::Result;
use crate::routing::UploadRouteLoader;
use crate::routing::upload_route_loader::CLASS as UPLOAD_ROUTE_LOADER;
use crate::security::UploadContextResolverInterface;
use crate::storage::flysystem::{FILESYSTEM_OPERATOR, FilesystemOperator};
use crate::storage::{PrunableStorageInterface, StorageInterface};
use crate::uploader_interface::{CLASS as UPLOADER_INTERFACE, UploaderInterface};
use crate::uploader_locator::{UploaderLocator, not_an_uploader};

/// `UploadedFileAccess::class`.
pub const UPLOADED_FILE_ACCESS: &str = "Symfony\\UX\\Upload\\Upload\\UploadedFileAccess";
/// `UploadTokenHandler::class`.
pub const UPLOAD_TOKEN_HANDLER: &str = "Symfony\\UX\\Upload\\Token\\UploadTokenHandler";
/// `ResumeTokenHandler::class`.
pub const RESUME_TOKEN_HANDLER: &str = "Symfony\\UX\\Upload\\Token\\ResumeTokenHandler";
/// `UploadPolicySigner::class`.
pub const UPLOAD_POLICY_SIGNER: &str = "Symfony\\UX\\Upload\\Policy\\UploadPolicySigner";
/// `SymfonyUploadUrlGenerator::class`.
pub const SYMFONY_UPLOAD_URL_GENERATOR: &str =
    "Symfony\\UX\\Upload\\Url\\SymfonyUploadUrlGenerator";
/// `UploadUrlGeneratorInterface::class`.
pub const UPLOAD_URL_GENERATOR_INTERFACE: &str =
    "Symfony\\UX\\Upload\\Url\\UploadUrlGeneratorInterface";
/// `StorageInterface::class`.
pub const STORAGE_INTERFACE: &str = "Symfony\\UX\\Upload\\Storage\\StorageInterface";
/// `PrunableStorageInterface::class`.
pub const PRUNABLE_STORAGE_INTERFACE: &str =
    "Symfony\\UX\\Upload\\Storage\\PrunableStorageInterface";
/// `LocalStorage::class`.
pub const LOCAL_STORAGE: &str = "Symfony\\UX\\Upload\\Storage\\LocalStorage";
/// `FlysystemStorage::class`.
pub const FLYSYSTEM_STORAGE: &str = "Symfony\\UX\\Upload\\Storage\\FlysystemStorage";
/// `InMemoryStorage::class`.
pub const IN_MEMORY_STORAGE: &str = "Symfony\\UX\\Upload\\Storage\\InMemoryStorage";
/// `UploadContextResolverInterface::class`.
pub const UPLOAD_CONTEXT_RESOLVER_INTERFACE: &str =
    "Symfony\\UX\\Upload\\Security\\UploadContextResolverInterface";
/// `AnonymousUploadContextResolver::class`.
pub const ANONYMOUS_UPLOAD_CONTEXT_RESOLVER: &str =
    "Symfony\\UX\\Upload\\Security\\AnonymousUploadContextResolver";
/// `SymfonySecurityUploadContextResolver::class`.
pub const SYMFONY_SECURITY_UPLOAD_CONTEXT_RESOLVER: &str =
    "Symfony\\UX\\Upload\\Security\\SymfonySecurityUploadContextResolver";

/// A storage service, with its `PrunableStorageInterface` when it has one.
struct StorageService {
    storage: Arc<dyn StorageInterface>,
    prunable: Option<Arc<dyn PrunableStorageInterface>>,
}

/// A storage of the class `class` as a service.
#[must_use]
pub fn storage_value(class: &str, storage: Arc<dyn StorageInterface>) -> Value {
    let service = StorageService {
        storage,
        prunable: None,
    };
    ServiceObject::value(class, &[STORAGE_INTERFACE], Arc::new(service))
}

/// A storage of the class `class` that `ux-upload:cleanup` can clean.
#[must_use]
pub fn prunable_storage_value<T>(class: &str, storage: Arc<T>) -> Value
where
    T: StorageInterface + PrunableStorageInterface + 'static,
{
    let service = StorageService {
        storage: Arc::<T>::clone(&storage),
        prunable: Some(storage),
    };
    ServiceObject::value(
        class,
        &[STORAGE_INTERFACE, PRUNABLE_STORAGE_INTERFACE],
        Arc::new(service),
    )
}

/// The storage of a service.
#[must_use]
pub fn storage_of(value: &Value) -> Option<Arc<dyn StorageInterface>> {
    ServiceObject::<StorageService>::of(value).map(|service| Arc::clone(&service.storage))
}

/// The storage of a service, when it can be cleaned.
#[must_use]
pub fn prunable_storage_of(value: &Value) -> Option<Arc<dyn PrunableStorageInterface>> {
    ServiceObject::<StorageService>::of(value)?.prunable.clone()
}

/// A context resolver of the class `class` as a service.
#[must_use]
pub fn context_resolver_value(
    class: &str,
    resolver: Arc<dyn UploadContextResolverInterface>,
) -> Value {
    ServiceObject::value(class, &[UPLOAD_CONTEXT_RESOLVER_INTERFACE], resolver)
}

/// A filesystem of the class `class` as a service, for
/// `ux_upload.flysystem_service`.
#[must_use]
pub fn filesystem_value(class: &str, filesystem: Arc<dyn FilesystemOperator>) -> Value {
    ServiceObject::value(class, &[FILESYSTEM_OPERATOR], filesystem)
}

/// The Rust value of a service: an uploader is a `dyn UploaderInterface`,
/// and a service without an interface is its own type.
#[must_use]
pub fn service_of<T: ?Sized + Send + Sync + 'static>(value: &Value) -> Option<Arc<T>> {
    ServiceObject::<T>::of(value)
}

/// An uploader as a service of the class `class`.
#[must_use]
pub fn uploader_value(class: &str, uploader: Arc<dyn UploaderInterface>) -> Value {
    ServiceObject::value(class, &[UPLOADER_INTERFACE], uploader)
}

/// The service locator `ux_upload.uploaders` as the uploaders in it.
#[must_use]
pub fn uploader_locator_of(service: &Value) -> Arc<dyn UploaderLocator> {
    Arc::new(ContainerUploaders(service.clone()))
}

/// The service locator `ux_upload.uploaders`.
struct ContainerUploaders(Value);

impl UploaderLocator for ContainerUploaders {
    fn find(&self, name: &str) -> Result<Option<Arc<dyn UploaderInterface>>> {
        let locator = self
            .0
            .as_object()
            .and_then(|object| object.downcast_ref::<ServiceLocator>())
            .filter(|locator| locator.has(name));
        let Some(locator) = locator else {
            return Ok(None);
        };
        let service = locator
            .get(name)
            .map_err(|error| Thrown::new(error.class(), error.message(), error.code()))?;
        service_of(&service)
            .map(Some)
            .ok_or_else(|| not_an_uploader(name))
    }
}

/// The `UploadRouteLoader` service.
#[derive(Debug)]
struct UploadRouteLoaderObject;

impl PhpObject for UploadRouteLoaderObject {
    fn class(&self) -> &str {
        UPLOAD_ROUTE_LOADER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<StdResult<Value, Thrown>> {
        name.eq_ignore_ascii_case("__invoke").then(|| {
            UploadRouteLoader
                .invoke()
                .map(|routes| RouteCollectionObject::new(routes).to_value())
                .map_err(|error| error.to_thrown())
        })
    }
}

impl Callable for FileValidationListener {
    fn class(&self) -> &'static str {
        FILE_VALIDATION_LISTENER
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> StdResult<(), Throwable> {
        if !method.eq_ignore_ascii_case("__invoke") {
            return Err(UndefinedMethod::error(FILE_VALIDATION_LISTENER, method));
        }
        let given = event.class().to_owned();
        let event = event
            .downcast_mut::<UploadAssembledEvent>()
            .ok_or_else(|| {
                Throwable::from(format!(
                    "{FILE_VALIDATION_LISTENER}::__invoke(): Argument #1 ($event) must be of type {}, {given} given",
                    UploadAssembledEvent::CLASS
                ))
            })?;
        self.invoke(event).map_err(Throwable::from)
    }
}
