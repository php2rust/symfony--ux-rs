//! The constructors of the service classes, with their parameters.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_console::application::SharedCommand;
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_event_dispatcher::dependency_injection::{CallableObject, dispatcher_of};
use symfony_form::dependency_injection::services::{ServiceObject, form_type_value};
use symfony_http_foundation::uri_signer::UriSigner;
use symfony_http_kernel::services::UriSignerObject;
use symfony_lock::dependency_injection::lock_factory_of;
use symfony_mime::dependency_injection::mime_types_object::MimeTypesObject;
use symfony_rate_limiter::service_object::RateLimiterFactoryObject;
use symfony_security_bundle::Security;
use symfony_security_bundle::services::ServiceObject as SecurityServiceObject;
use symfony_security_csrf::values::token_manager_of;
use symfony_translation_contracts::translator_object::TranslatorObject;

use super::{
    ANONYMOUS_UPLOAD_CONTEXT_RESOLVER, FLYSYSTEM_STORAGE, IN_MEMORY_STORAGE, LOCAL_STORAGE,
    PRUNABLE_STORAGE_INTERFACE, RESUME_TOKEN_HANDLER, STORAGE_INTERFACE,
    SYMFONY_SECURITY_UPLOAD_CONTEXT_RESOLVER, SYMFONY_UPLOAD_URL_GENERATOR,
    UPLOAD_CONTEXT_RESOLVER_INTERFACE, UPLOAD_POLICY_SIGNER, UPLOAD_TOKEN_HANDLER,
    UPLOAD_URL_GENERATOR_INTERFACE, UPLOADED_FILE_ACCESS, UploadRouteLoaderObject,
    context_resolver_value, prunable_storage_of, prunable_storage_value, service_of, storage_of,
    uploader_locator_of, uploader_value,
};
use crate::command::CleanupCommand;
use crate::command::cleanup_command::CLASS as CLEANUP_COMMAND;
use crate::controller::UploadController;
use crate::controller::upload_controller::CLASS as UPLOAD_CONTROLLER;
use crate::event_listener::FileValidationListener;
use crate::event_listener::file_validation_listener::{
    CLASS as FILE_VALIDATION_LISTENER, Constraints,
};
use crate::exception::{Error, Result};
use crate::form::UploadType;
use crate::form::upload_type::{CLASS as UPLOAD_TYPE, UploadTypeArguments};
use crate::policy::UploadPolicySigner;
use crate::routing::upload_route_loader::CLASS as UPLOAD_ROUTE_LOADER;
use crate::security::{
    AnonymousUploadContextResolver, AnonymousUploads, SymfonySecurityUploadContextResolver,
    UploadContextResolverInterface,
};
use crate::storage::flysystem::{FILESYSTEM_OPERATOR, FilesystemOperator};
use crate::storage::{
    CompletedPrefix, FlysystemStorage, InMemoryStorage, LocalStorage, StorageInterface,
};
use crate::token::{ResumeTokenHandler, UploadTokenHandler};
use crate::upload::UploadedFileAccess;
use crate::uploader::{CLASS as UPLOADER, DistributedLock, Uploader, UploaderOptions};
use crate::uploader_interface::{CLASS as UPLOADER_INTERFACE, UploaderInterface};
use crate::uploader_locator::UploaderLocator;
use crate::url::{
    RouterUrlGenerator, SymfonyUploadUrlGenerator, UploadUrlGeneratorInterface, UrlGenerator,
};

const URI_SIGNER: &str = "Symfony\\Component\\HttpFoundation\\UriSigner";
const URL_GENERATOR_INTERFACE: &str =
    "Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface";
const EVENT_DISPATCHER_INTERFACE: &str = "Psr\\EventDispatcher\\EventDispatcherInterface";
const LOCK_FACTORY: &str = "?Symfony\\Component\\Lock\\LockFactory";
const FILESYSTEM: &str = "Symfony\\Component\\Filesystem\\Filesystem";
const MIME_TYPES_INTERFACE: &str = "Symfony\\Component\\Mime\\MimeTypesInterface";
const CONTAINER_INTERFACE: &str = "?Psr\\Container\\ContainerInterface";
const LOGGER_INTERFACE: &str = "?Psr\\Log\\LoggerInterface";
const TRANSLATOR_INTERFACE: &str = "?Symfony\\Contracts\\Translation\\TranslatorInterface";
const CSRF_TOKEN_MANAGER_INTERFACE: &str =
    "?Symfony\\Component\\Security\\Csrf\\CsrfTokenManagerInterface";
const RATE_LIMITER_FACTORY_INTERFACE: &str =
    "?Symfony\\Component\\RateLimiter\\RateLimiterFactoryInterface";
const SECURITY: &str = "?Symfony\\Bundle\\SecurityBundle\\Security";

/// A service class: its name, its interfaces, its constructor and the
/// parameters of the constructor.
struct Service {
    class: &'static str,
    interfaces: &'static [&'static str],
    construct: fn(&Arguments<'_>) -> DiResult<Value>,
    parameters: Vec<ParameterMetadata>,
}

/// A required parameter.
fn required(name: &str, type_: &str) -> ParameterMetadata {
    ParameterMetadata::new(name, Some(type_))
}

/// A parameter with a default value. PHP makes the default object of
/// `$contextResolver` and `$filesystem`; here the constructor does it.
fn optional(name: &str, type_: &str, default: impl Into<Value>) -> ParameterMetadata {
    ParameterMetadata::new(name, Some(type_)).with_default(default.into())
}

/// The arguments of a constructor, by position or by name.
struct Arguments<'a> {
    class: &'static str,
    parameters: &'a [ParameterMetadata],
    given: &'a PhpArray,
}

impl Arguments<'_> {
    fn position(&self, name: &str) -> Option<usize> {
        self.parameters
            .iter()
            .position(|parameter| parameter.name == name)
    }

    /// The argument `name`, else its default value.
    fn get(&self, name: &str) -> Value {
        let position = self.position(name).and_then(|i| i64::try_from(i).ok());
        position
            .and_then(|position| self.given.get(&Key::Int(position)))
            .or_else(|| self.given.get(&Key::from(name)))
            .or_else(|| self.given.get(&Key::from(format!("${name}"))))
            .cloned()
            .or_else(|| self.parameters[self.position(name)?].default.clone())
            .unwrap_or_default()
    }

    fn type_error(&self, name: &str) -> DiError {
        let position = self.position(name).unwrap_or_default();
        let type_ = self.parameters[position].type_.clone().unwrap_or_default();
        DiError::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{}::__construct(): Argument #{} (${name}) must be of type {type_}, {} given",
                self.class,
                position + 1,
                self.get(name).debug_type()
            ),
        )
    }

    /// The argument as a `T`; a lazy service, such as `uri_signer`, is
    /// initialized.
    fn required<T>(&self, name: &str, of: impl FnOnce(&Value) -> Option<T>) -> DiResult<T> {
        let value = initialize_lazy_object(&self.get(name))?;
        of(&value).ok_or_else(|| self.type_error(name))
    }

    fn nullable<T>(&self, name: &str, of: impl FnOnce(&Value) -> Option<T>) -> DiResult<Option<T>> {
        if self.get(name).is_null() {
            return Ok(None);
        }
        self.required(name, of).map(Some)
    }

    fn int(&self, name: &str) -> DiResult<i64> {
        self.required(name, |value| match value {
            Value::Int(value) => Some(*value),
            _ => None,
        })
    }

    fn text(&self, name: &str) -> String {
        text(&self.get(name))
    }

    fn texts(&self, name: &str) -> Vec<String> {
        match self.get(name) {
            Value::Array(texts) => texts.values().map(text).collect(),
            _ => Vec::new(),
        }
    }

    fn is_enabled(&self, name: &str) -> bool {
        self.get(name).is_truthy()
    }

    fn signer(&self, name: &str) -> DiResult<Arc<UriSigner>> {
        self.required(name, UriSignerObject::of)
    }

    /// The `router` service.
    fn url_generator(&self) -> DiResult<Arc<dyn UrlGenerator>> {
        let router = self.get("urlGenerator");
        if router.as_object().is_none() {
            return Err(self.type_error("urlGenerator"));
        }
        Ok(Arc::new(RouterUrlGenerator::new(router)))
    }

    fn uploaders(&self) -> DiResult<Option<Arc<dyn UploaderLocator>>> {
        self.nullable("uploaders", |uploaders| {
            uploaders
                .as_object()
                .filter(|object| object.downcast_ref::<ServiceLocator>().is_some())?;
            Some(uploader_locator_of(uploaders))
        })
    }

    fn context_resolver(&self) -> DiResult<Arc<dyn UploadContextResolverInterface>> {
        let resolver: Option<Arc<dyn UploadContextResolverInterface>> =
            self.nullable("contextResolver", service_of)?;
        Ok(resolver.unwrap_or_else(|| Arc::new(AnonymousUploadContextResolver)))
    }

    fn anonymous_uploads(&self) -> AnonymousUploads {
        if self.is_enabled("allowAnonymous") {
            AnonymousUploads::Allowed
        } else {
            AnonymousUploads::Denied
        }
    }

    fn token_handler(&self) -> DiResult<UploadTokenHandler> {
        let handler: Arc<UploadTokenHandler> = self.required("tokenHandler", service_of)?;
        Ok((*handler).clone())
    }

    fn policy_signer(&self) -> DiResult<Option<UploadPolicySigner>> {
        let signer: Option<Arc<UploadPolicySigner>> = self.nullable("policySigner", service_of)?;
        Ok(signer.map(|signer| (*signer).clone()))
    }
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// The exception of a constructor, as the container throws it.
fn constructed<T>(result: Result<T>) -> DiResult<T> {
    result.map_err(|error: Error| {
        let thrown = error.to_thrown();
        DiError::new(
            ErrorKind::Other(thrown.class),
            thrown.message.to_string_lossy(),
        )
    })
}

/// A service without an interface.
fn object<T: Send + Sync + 'static>(class: &'static str, service: T) -> Value {
    ServiceObject::value(class, &[], Arc::new(service))
}

fn uploaded_file_access() -> Service {
    Service {
        class: UPLOADED_FILE_ACCESS,
        interfaces: &[],
        construct: |arguments| {
            let access = UploadedFileAccess::new(arguments.required("storage", storage_of)?);
            Ok(object(UPLOADED_FILE_ACCESS, access))
        },
        parameters: vec![required("storage", STORAGE_INTERFACE)],
    }
}

fn upload_token_handler() -> Service {
    Service {
        class: UPLOAD_TOKEN_HANDLER,
        interfaces: &[],
        construct: |arguments| {
            let access: UploadedFileAccess = arguments.required("access", |access| {
                service_of::<UploadedFileAccess>(access)
                    .map(|access| (*access).clone())
                    .or_else(|| storage_of(access).map(UploadedFileAccess::new))
            })?;
            let handler = constructed(UploadTokenHandler::new(
                arguments.signer("signer")?,
                access,
                Some(arguments.int("ttl")?),
                Some(arguments.context_resolver()?),
                Some(&arguments.text("completedPrefix")),
            ))?;
            Ok(object(UPLOAD_TOKEN_HANDLER, handler))
        },
        parameters: vec![
            required("signer", URI_SIGNER),
            ParameterMetadata::new(
                "access",
                Some(&format!("{STORAGE_INTERFACE}|{UPLOADED_FILE_ACCESS}")),
            ),
            optional("ttl", "int", UploadTokenHandler::DEFAULT_TTL),
            optional(
                "contextResolver",
                UPLOAD_CONTEXT_RESOLVER_INTERFACE,
                Value::Null,
            ),
            optional("completedPrefix", "string", CompletedPrefix::DEFAULT),
        ],
    }
}

fn resume_token_handler() -> Service {
    Service {
        class: RESUME_TOKEN_HANDLER,
        interfaces: &[],
        construct: |arguments| {
            let handler =
                ResumeTokenHandler::new(arguments.signer("signer")?, arguments.int("ttl")?);
            Ok(object(RESUME_TOKEN_HANDLER, handler))
        },
        parameters: vec![
            required("signer", URI_SIGNER),
            optional("ttl", "int", ResumeTokenHandler::DEFAULT_TTL),
        ],
    }
}

fn upload_policy_signer() -> Service {
    Service {
        class: UPLOAD_POLICY_SIGNER,
        interfaces: &[],
        construct: |arguments| {
            let signer =
                UploadPolicySigner::new(arguments.signer("signer")?, arguments.int("ttl")?);
            Ok(object(UPLOAD_POLICY_SIGNER, signer))
        },
        parameters: vec![
            required("signer", URI_SIGNER),
            optional("ttl", "int", UploadPolicySigner::DEFAULT_TTL),
        ],
    }
}

fn upload_url_generator() -> Service {
    Service {
        class: SYMFONY_UPLOAD_URL_GENERATOR,
        interfaces: &[UPLOAD_URL_GENERATOR_INTERFACE],
        construct: |arguments| {
            let generator: Arc<dyn UploadUrlGeneratorInterface> =
                Arc::new(constructed(SymfonyUploadUrlGenerator::new(
                    arguments.url_generator()?,
                    arguments.signer("uriSigner")?,
                    arguments.int("signatureExpiry")?,
                ))?);
            Ok(ServiceObject::value(
                SYMFONY_UPLOAD_URL_GENERATOR,
                &[UPLOAD_URL_GENERATOR_INTERFACE],
                generator,
            ))
        },
        parameters: vec![
            required("urlGenerator", URL_GENERATOR_INTERFACE),
            required("uriSigner", URI_SIGNER),
            optional(
                "signatureExpiry",
                "int",
                SymfonyUploadUrlGenerator::DEFAULT_SIGNATURE_EXPIRY,
            ),
        ],
    }
}

fn storages() -> [Service; 3] {
    let completed_prefix = || optional("completedPrefix", "string", CompletedPrefix::DEFAULT);
    let lock_factory = || optional("lockFactory", LOCK_FACTORY, Value::Null);
    let interfaces = &[STORAGE_INTERFACE, PRUNABLE_STORAGE_INTERFACE];
    [
        Service {
            class: LOCAL_STORAGE,
            interfaces,
            construct: |arguments| {
                let storage = constructed(LocalStorage::new(
                    arguments.text("directory"),
                    arguments.text("tempDir"),
                    Some(&arguments.text("completedPrefix")),
                    arguments.nullable("lockFactory", lock_factory_of)?,
                ))?;
                Ok(prunable_storage_value(LOCAL_STORAGE, Arc::new(storage)))
            },
            parameters: vec![
                required("directory", "string"),
                required("tempDir", "string"),
                optional("filesystem", FILESYSTEM, Value::Null),
                completed_prefix(),
                lock_factory(),
            ],
        },
        Service {
            class: FLYSYSTEM_STORAGE,
            interfaces,
            construct: |arguments| {
                let filesystem: Arc<dyn FilesystemOperator> =
                    arguments.required("filesystem", service_of)?;
                let temp_dir = arguments.get("assemblyTempDir");
                let temp_dir = (!temp_dir.is_null()).then(|| text(&temp_dir));
                let storage = constructed(FlysystemStorage::new(
                    filesystem,
                    temp_dir.as_deref(),
                    Some(&arguments.text("completedPrefix")),
                    arguments.nullable("lockFactory", lock_factory_of)?,
                ))?;
                Ok(prunable_storage_value(FLYSYSTEM_STORAGE, Arc::new(storage)))
            },
            parameters: vec![
                required("filesystem", FILESYSTEM_OPERATOR),
                optional("assemblyTempDir", "?string", Value::Null),
                completed_prefix(),
                lock_factory(),
            ],
        },
        Service {
            class: IN_MEMORY_STORAGE,
            interfaces,
            construct: |arguments| {
                let prefix = arguments.text("completedPrefix");
                let storage = constructed(InMemoryStorage::new(Some(&prefix)))?;
                Ok(prunable_storage_value(IN_MEMORY_STORAGE, Arc::new(storage)))
            },
            parameters: vec![completed_prefix()],
        },
    ]
}

fn context_resolvers() -> [Service; 2] {
    [
        Service {
            class: ANONYMOUS_UPLOAD_CONTEXT_RESOLVER,
            interfaces: &[UPLOAD_CONTEXT_RESOLVER_INTERFACE],
            construct: |arguments| {
                let resolver = Arc::new(AnonymousUploadContextResolver);
                Ok(context_resolver_value(arguments.class, resolver))
            },
            parameters: Vec::new(),
        },
        Service {
            class: SYMFONY_SECURITY_UPLOAD_CONTEXT_RESOLVER,
            interfaces: &[UPLOAD_CONTEXT_RESOLVER_INTERFACE],
            construct: |arguments| {
                let security =
                    arguments.nullable("security", SecurityServiceObject::<Security>::of)?;
                let resolver = Arc::new(SymfonySecurityUploadContextResolver::new(security));
                Ok(context_resolver_value(arguments.class, resolver))
            },
            parameters: vec![required("security", SECURITY)],
        },
    ]
}

fn uploader() -> Service {
    Service {
        class: UPLOADER,
        interfaces: &[UPLOADER_INTERFACE],
        construct: |arguments| {
            let access: Option<Arc<UploadedFileAccess>> =
                arguments.nullable("uploadedFileAccess", service_of)?;
            let options = UploaderOptions {
                name: arguments.text("name"),
                chunk_size: arguments.int("chunkSize")?,
                parallel_chunks: arguments.int("parallelChunks")?,
                compression_enabled: arguments.is_enabled("compressionEnabled"),
                max_size: arguments.int("maxSize")?,
                allowed_types: arguments.texts("allowedTypes"),
                integrity_algorithm: arguments.text("integrityAlgorithm"),
                lock_factory: arguments.nullable("lockFactory", lock_factory_of)?,
                completed_ttl: arguments.int("completedTtl")?,
                max_pending_per_owner: arguments.int("maxPendingPerOwner")?,
                distributed_lock: if arguments.is_enabled("distributedLockGuaranteed") {
                    DistributedLock::Guaranteed
                } else {
                    DistributedLock::Unknown
                },
                uploaded_file_access: access.map(|access| (*access).clone()),
            };
            let uploader: Arc<dyn UploaderInterface> = Arc::new(constructed(Uploader::new(
                arguments.required("storage", storage_of)?,
                arguments.required("urlGenerator", service_of)?,
                arguments.required("dispatcher", dispatcher_of)?,
                options,
            ))?);
            Ok(uploader_value(UPLOADER, uploader))
        },
        parameters: vec![
            required("storage", STORAGE_INTERFACE),
            required("urlGenerator", UPLOAD_URL_GENERATOR_INTERFACE),
            required("dispatcher", EVENT_DISPATCHER_INTERFACE),
            optional("name", "string", "default"),
            optional("chunkSize", "int", 5 * 1024 * 1024),
            optional("parallelChunks", "int", 3),
            optional("compressionEnabled", "bool", false),
            optional("maxSize", "int", Uploader::DEFAULT_MAX_SIZE),
            optional("allowedTypes", "array", PhpArray::new()),
            optional("integrityAlgorithm", "string", "sha256"),
            optional("lockFactory", LOCK_FACTORY, Value::Null),
            optional("completedTtl", "int", Uploader::DEFAULT_COMPLETED_TTL),
            optional("maxPendingPerOwner", "int", 1000),
            optional("distributedLockGuaranteed", "bool", false),
            optional(
                "uploadedFileAccess",
                &format!("?{UPLOADED_FILE_ACCESS}"),
                Value::Null,
            ),
        ],
    }
}

fn file_validation_listener() -> Service {
    Service {
        class: FILE_VALIDATION_LISTENER,
        interfaces: &[],
        construct: |arguments| {
            let listener = FileValidationListener::new(
                arguments.required("mimeTypes", MimeTypesObject::of)?,
                arguments.uploaders()?,
                Constraints {
                    allowed_types: arguments.texts("allowedTypes"),
                    max_size: arguments.int("maxSize")?,
                },
                arguments.nullable("logger", logger_of)?,
            );
            Ok(CallableObject::new(Arc::new(listener)).into_value())
        },
        parameters: vec![
            required("mimeTypes", MIME_TYPES_INTERFACE),
            optional("uploaders", CONTAINER_INTERFACE, Value::Null),
            optional("allowedTypes", "array", PhpArray::new()),
            optional("maxSize", "int", 0),
            optional("logger", LOGGER_INTERFACE, Value::Null),
        ],
    }
}

fn upload_type() -> Service {
    Service {
        class: UPLOAD_TYPE,
        interfaces: &["Symfony\\Component\\Form\\FormTypeInterface"],
        construct: |arguments| {
            Ok(form_type_value(Arc::new(UploadType::new(
                UploadTypeArguments {
                    url_generator: arguments.url_generator()?,
                    token_handler: arguments.token_handler()?,
                    uploaders: arguments.uploaders()?,
                    translator: arguments.nullable("translator", TranslatorObject::of)?,
                    csrf_token_manager: arguments.nullable("csrfTokenManager", token_manager_of)?,
                    policy_signer: arguments.policy_signer()?,
                    context_resolver: arguments.context_resolver()?,
                    anonymous_uploads: arguments.anonymous_uploads(),
                },
            ))))
        },
        parameters: vec![
            required("urlGenerator", URL_GENERATOR_INTERFACE),
            required("tokenHandler", UPLOAD_TOKEN_HANDLER),
            optional("uploaders", CONTAINER_INTERFACE, Value::Null),
            optional("translator", TRANSLATOR_INTERFACE, Value::Null),
            optional(
                "csrfTokenManager",
                CSRF_TOKEN_MANAGER_INTERFACE,
                Value::Null,
            ),
            optional(
                "policySigner",
                &format!("?{UPLOAD_POLICY_SIGNER}"),
                Value::Null,
            ),
            optional(
                "contextResolver",
                UPLOAD_CONTEXT_RESOLVER_INTERFACE,
                Value::Null,
            ),
            optional("allowAnonymous", "bool", false),
        ],
    }
}

fn upload_controller() -> Service {
    Service {
        class: UPLOAD_CONTROLLER,
        interfaces: &[],
        construct: |arguments| {
            let resume_token_handler: Option<Arc<ResumeTokenHandler>> =
                arguments.nullable("resumeTokenHandler", service_of)?;
            let storage: Arc<dyn StorageInterface> = arguments.required("storage", storage_of)?;
            let controller = UploadController {
                uploader: arguments.required("uploader", service_of)?,
                url_generator: arguments.required("urlGenerator", service_of)?,
                token_handler: arguments.token_handler()?,
                storage,
                uploaders: arguments.uploaders()?,
                logger: arguments.nullable("logger", logger_of)?,
                csrf_token_manager: arguments.nullable("csrfTokenManager", token_manager_of)?,
                init_rate_limiter: arguments
                    .nullable("initRateLimiter", RateLimiterFactoryObject::of)?,
                context_resolver: arguments.context_resolver()?,
                policy_signer: arguments.policy_signer()?,
                resume_token_handler: resume_token_handler.map(|handler| (*handler).clone()),
                anonymous_uploads: arguments.anonymous_uploads(),
            };
            Ok(object(UPLOAD_CONTROLLER, controller))
        },
        parameters: vec![
            required("uploader", UPLOADER_INTERFACE),
            required("urlGenerator", UPLOAD_URL_GENERATOR_INTERFACE),
            required("tokenHandler", UPLOAD_TOKEN_HANDLER),
            required("storage", STORAGE_INTERFACE),
            optional("uploaders", CONTAINER_INTERFACE, Value::Null),
            optional("logger", LOGGER_INTERFACE, Value::Null),
            optional(
                "csrfTokenManager",
                CSRF_TOKEN_MANAGER_INTERFACE,
                Value::Null,
            ),
            optional(
                "initRateLimiter",
                RATE_LIMITER_FACTORY_INTERFACE,
                Value::Null,
            ),
            optional(
                "contextResolver",
                UPLOAD_CONTEXT_RESOLVER_INTERFACE,
                Value::Null,
            ),
            optional(
                "policySigner",
                &format!("?{UPLOAD_POLICY_SIGNER}"),
                Value::Null,
            ),
            optional(
                "resumeTokenHandler",
                &format!("?{RESUME_TOKEN_HANDLER}"),
                Value::Null,
            ),
            optional("allowAnonymous", "bool", false),
        ],
    }
}

fn upload_route_loader() -> Service {
    Service {
        class: UPLOAD_ROUTE_LOADER,
        interfaces: &[],
        construct: |_| Ok(Value::new_object(UploadRouteLoaderObject)),
        parameters: Vec::new(),
    }
}

fn cleanup_command() -> Service {
    Service {
        class: CLEANUP_COMMAND,
        interfaces: &[],
        construct: |arguments| {
            let storage = arguments.required("storage", prunable_storage_of)?;
            let command = CleanupCommand::command(storage).map_err(|error| {
                DiError::new(ErrorKind::Other(error.class().to_owned()), error.message())
            })?;
            Ok(SharedCommand::new(command).to_value())
        },
        parameters: vec![required("storage", PRUNABLE_STORAGE_INTERFACE)],
    }
}

/// Gives the classes of the package their Rust constructors. Metadata that
/// the registry has already, recorded from PHP, stays.
pub fn register_classes(registry: &mut ClassRegistry) {
    for interface in [
        STORAGE_INTERFACE,
        PRUNABLE_STORAGE_INTERFACE,
        UPLOADER_INTERFACE,
        UPLOAD_URL_GENERATOR_INTERFACE,
        UPLOAD_CONTEXT_RESOLVER_INTERFACE,
    ] {
        if registry.class(interface).is_none() {
            registry.add_class(ClassMetadata::interface(interface));
        }
    }
    let services = [
        uploaded_file_access(),
        upload_token_handler(),
        resume_token_handler(),
        upload_policy_signer(),
        upload_url_generator(),
        uploader(),
        file_validation_listener(),
        upload_type(),
        upload_controller(),
        upload_route_loader(),
        cleanup_command(),
    ];
    for service in services
        .into_iter()
        .chain(storages())
        .chain(context_resolvers())
    {
        let Service {
            class,
            interfaces,
            construct,
            parameters,
        } = service;
        let mut metadata = registry.class(class).map_or_else(
            || ClassMetadata::class(class).with_interfaces(interfaces),
            |class| (*class).clone(),
        );
        if metadata.declared_method("__construct").is_none() && !parameters.is_empty() {
            let constructor = MethodMetadata::public("__construct");
            metadata = metadata.with_method(constructor.with_parameters(parameters.clone()));
        }
        registry.add_class(metadata.with_constructor(move |arguments| {
            construct(&Arguments {
                class,
                parameters: &parameters,
                given: arguments,
            })
        }));
    }
}
