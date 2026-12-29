//! Port of `UXUploadBundleExtensionTest`.
//!
//! Upstream: symfony/ux-upload tests/Bundle/UXUploadBundleExtensionTest.php

use std::env::temp_dir;
use std::sync::Arc;

use php_value::{Handle, PhpArray, Value, clock, php_array, vars};
use rstest::rstest;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_event_dispatcher::ListenerIntrospectionInterface as _;
use symfony_event_dispatcher::dependency_injection::full_dispatcher_of;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::session::Session;
use symfony_ux_upload::command::cleanup_command;
use symfony_ux_upload::controller::{UploadController, upload_controller};
use symfony_ux_upload::dependency_injection::service_objects::{
    ANONYMOUS_UPLOAD_CONTEXT_RESOLVER, FLYSYSTEM_STORAGE, LOCAL_STORAGE,
    PRUNABLE_STORAGE_INTERFACE, STORAGE_INTERFACE, SYMFONY_SECURITY_UPLOAD_CONTEXT_RESOLVER,
    UPLOAD_CONTEXT_RESOLVER_INTERFACE, service_of, storage_of, uploader_locator_of,
};
use symfony_ux_upload::event::UploadAssembledEvent;
use symfony_ux_upload::event_listener::{FileValidationListener, file_validation_listener};
use symfony_ux_upload::test::UploadedFileFactory;
use symfony_ux_upload::token::UploadTokenHandler;
use symfony_ux_upload::uploader::{self, Uploader};
use symfony_ux_upload::uploader_interface::{
    CLASS as UPLOADER_INTERFACE, NewUpload, UploaderInterface,
};
use symfony_ux_upload::ux_upload_bundle::{ASSETS_DIST, DIR, TRANSLATIONS, UxUploadBundle};

use super::{csrf_token, new_session, request, request_stack};
use crate::helpers::{assert_same, field, json_encode, random_id, text};
use crate::test_kernel::{Booted, ExtensionOptions, FILESYSTEM, TestKernel, boot};

fn try_boot(config: PhpArray) -> Result<Booted, String> {
    let options = ExtensionOptions {
        config,
        ..ExtensionOptions::default()
    };
    boot(TestKernel::Extension(options)).map_err(|error| format!("{}: {error}", error.class()))
}

fn boot_kernel(config: PhpArray) -> Booted {
    try_boot(config).unwrap()
}

/// `$container->get(UploaderInterface::class)`.
fn uploader(kernel: &Booted) -> Arc<dyn UploaderInterface> {
    let service = kernel.get(UPLOADER_INTERFACE);
    assert_eq!(class(&service), uploader::CLASS);
    service_of::<dyn UploaderInterface>(&service).unwrap()
}

/// `$container->get('test.uploaders')->get($name)`.
fn named_uploader(kernel: &Booted, name: &str) -> Arc<dyn UploaderInterface> {
    let uploaders = uploader_locator_of(&kernel.get("test.uploaders"));
    uploaders.find(name).unwrap().unwrap()
}

/// `$value::class`.
fn class(value: &Value) -> String {
    value.as_object().expect("an object").class().to_owned()
}

#[rstest]
fn testLoadExtensionWithDefaultConfig() {
    let uploader = uploader(&boot_kernel(PhpArray::new()));
    assert_eq!(uploader.get_name(), "default");
    let config = uploader.get_config();
    assert_eq!(config.chunk_size, 5 * 1024 * 1024);
    assert_eq!(config.max_size, Uploader::DEFAULT_MAX_SIZE);
    assert_eq!(config.allowed_types, Vec::<String>::new());
}

#[rstest]
fn testPrependsOptionalFrameworkAndTwigConfiguration() {
    let mut container = ContainerBuilder::new();
    let mut classes = ClassRegistry::new();
    for name in [
        "Symfony\\Component\\AssetMapper\\AssetMapperInterface",
        "Symfony\\Component\\Translation\\Translator",
    ] {
        classes.add_class(ClassMetadata::class(name));
    }
    container.set_class_registry(Arc::new(classes));
    for (name, value) in [
        (
            "kernel.bundles",
            php_array! { "TwigBundle" => "Symfony\\Bundle\\TwigBundle\\TwigBundle" }.into(),
        ),
        ("kernel.environment", Value::from("test")),
        ("kernel.build_dir", Value::from("/tmp/build")),
    ] {
        container.set_parameter(name, value).unwrap();
    }
    let extension = UxUploadBundle::bundle().get_container_extension();
    let extension = extension.unwrap().unwrap();
    extension.prepend(&mut container).unwrap().unwrap();

    let twig = php_array! { "form_themes" => php_array!["@UXUpload/form_theme.html.twig"] };
    assert_same(
        PhpArray::list([twig.into()]),
        PhpArray::list(container.get_extension_config("twig")),
    );
    let framework = php_array! {
        "asset_mapper" => php_array! {
            "paths" => php_array! { ASSETS_DIST => "@symfony/ux-upload" },
        },
        "translator" => php_array! { "paths" => php_array![TRANSLATIONS] },
    };
    assert_same(
        PhpArray::list([framework.into()]),
        PhpArray::list(container.get_extension_config("framework")),
    );
}

#[rstest]
fn testFileValidationListenerRunsAtItsDocumentedPriority() {
    let kernel = boot_kernel(PhpArray::new());
    let dispatcher = full_dispatcher_of(&kernel.get("event_dispatcher")).unwrap();
    let listener = dispatcher
        .get_listeners(UploadAssembledEvent::CLASS)
        .into_iter()
        .find(|listener| {
            let service = listener.object();
            service.is_some_and(|service| service.class() == file_validation_listener::CLASS)
        })
        .expect("the file validation listener is registered for UploadAssembledEvent");
    assert_eq!(
        dispatcher.get_listener_priority(UploadAssembledEvent::CLASS, &listener),
        Some(FileValidationListener::PRIORITY)
    );
}

#[rstest]
#[case::without_security(false, ANONYMOUS_UPLOAD_CONTEXT_RESOLVER)]
#[case::with_security(true, SYMFONY_SECURITY_UPLOAD_CONTEXT_RESOLVER)]
fn testSecurityContextResolverIsEnabledOnlyWhenSecurityBundleIsActive(
    #[case] security_bundle: bool,
    #[case] expected: &str,
) {
    let options = ExtensionOptions {
        security_bundle,
        ..ExtensionOptions::default()
    };
    let kernel = boot(TestKernel::Extension(options)).unwrap();
    let resolver = kernel.get(UPLOAD_CONTEXT_RESOLVER_INTERFACE);
    assert_eq!(class(&resolver), expected);
}

#[rstest]
fn testLoadExtensionWithCustomConfig() {
    let uploader = uploader(&boot_kernel(php_array! {
        "chunk_size" => "10M",
        "parallel_chunks" => 5,
        "compression" => false,
        "max_size" => 10_000_000,
        "allowed_types" => php_array!["image/jpeg", "image/png"],
    }));
    let config = uploader.get_config();
    assert_eq!(config.chunk_size, 10 * 1024 * 1024);
    assert_eq!(config.max_size, 10_000_000);
    assert_eq!(config.allowed_types, ["image/jpeg", "image/png"]);
}

/// `initRequest($token, $session, $ip)`.
fn init_request(token: &str, session: &Arc<Session>, ip: Option<&str>) -> Handle<Request> {
    let mut server = php_array! {
        "CONTENT_TYPE" => "application/json",
        "HTTP_X_CSRF_TOKEN" => token,
    };
    if let Some(ip) = ip {
        server.insert("REMOTE_ADDR", Value::from(ip));
    }
    let content = json_encode(php_array! {
        "filename" => "test.txt",
        "fileSize" => 4,
        "mimeType" => "text/plain",
    });
    let create = Create {
        method: Some("POST".into()),
        server,
        content: content.as_str().into(),
        ..Create::default()
    };
    request("/upload/init", create, session)
}

/// The status of the answer to `$controller->init($request)`.
fn init(kernel: &Booted, request: &Handle<Request>) -> i64 {
    let controller = kernel.get(upload_controller::CLASS);
    let controller = service_of::<UploadController>(&controller).unwrap();
    let requests = request_stack(kernel);
    requests.push(request.clone());
    let response = controller.init(request).unwrap();
    requests.pop();
    response.get_status_code()
}

#[rstest]
fn testCsrfTokenIsGeneratedAndValidatedThroughContainer() {
    let kernel = boot_kernel(php_array! { "allow_anonymous" => true });
    let session = new_session();
    let token = csrf_token(&kernel, &session);
    assert_ne!(token, "");

    assert_eq!(init(&kernel, &init_request("", &session, None)), 403);
    assert_eq!(init(&kernel, &init_request(&token, &session, None)), 200);
}

#[rstest]
fn testLocalStorageAndPrunableStorageUseTheSameService() {
    let kernel = boot_kernel(PhpArray::new());
    let storage = kernel.get(STORAGE_INTERFACE);
    assert_eq!(class(&storage), LOCAL_STORAGE);
    assert_same(storage, kernel.get(PRUNABLE_STORAGE_INTERFACE));
}

fn named(uploader: PhpArray) -> PhpArray {
    php_array! { "uploaders" => php_array! { "documents" => uploader } }
}

#[rstest]
#[case::chunk_size_below_the_minimum(
    php_array! { "chunk_size" => "32K" },
    "\"chunk_size\" must be at least 64K"
)]
#[case::chunk_size_above_the_maximum(
    php_array! { "chunk_size" => "65M" },
    "\"chunk_size\" cannot exceed"
)]
#[case::negative_maximum_size(
    php_array! { "max_size" => -1 },
    "\"max_size\" cannot be negative"
)]
#[case::named_uploader_chunk_size_below_the_minimum(
    named(php_array! { "chunk_size" => "32K" }),
    "\"uploaders.documents.chunk_size\" must be at least 64K"
)]
#[case::named_uploader_chunk_size_above_the_maximum(
    named(php_array! { "chunk_size" => "65M" }),
    "\"uploaders.documents.chunk_size\" cannot exceed"
)]
#[case::named_uploader_parallelism_above_the_maximum(
    named(php_array! { "parallel_chunks" => 11 }),
    ""
)]
#[case::named_uploader_negative_maximum_size(
    named(php_array! { "max_size" => -1 }),
    "\"uploaders.documents.max_size\" cannot be negative"
)]
#[case::distributed_deployment_without_a_shared_lock(
    php_array! { "deployment" => "distributed" },
    "\"ux_upload.shared_lock: true\""
)]
#[case::distributed_deployment_with_local_storage(
    php_array! { "deployment" => "distributed", "shared_lock" => true },
    "cannot use \"storage: local\""
)]
#[case::removed_local_storage_public_path(
    php_array! {
        "local_storage" => php_array! {
            "directory" => "%kernel.project_dir%/var/tests/uploads/storage",
            "public_path" => "/uploads",
        },
    },
    ""
)]
fn testRejectsInvalidConfiguration(#[case] config: PhpArray, #[case] message: &str) {
    assert_invalid_configuration(config, message);
}

#[track_caller]
fn assert_invalid_configuration(config: PhpArray, message: &str) {
    let error = try_boot(config).err().expect("an exception");
    assert!(error.contains("InvalidConfigurationException"), "{error}");
    assert!(error.contains(message), "{error}");
}

#[rstest]
fn testNamedUploaderInheritsGlobalDefaults() {
    let kernel = boot_kernel(php_array! {
        "chunk_size" => "8M",
        "max_size" => "200M",
        "allowed_types" => php_array!["application/pdf"],
        "uploaders" => php_array! { "minimal" => PhpArray::new() },
    });
    let uploader = named_uploader(&kernel, "minimal");
    let config = uploader.get_config();
    assert_eq!(config.chunk_size, 8 * 1024 * 1024);
    assert_eq!(config.max_size, 200 * 1024 * 1024);
    assert_eq!(config.allowed_types, ["application/pdf"]);
}

#[rstest]
fn testNamedUploaderCanExplicitlyAllowAllTypes() {
    let kernel = boot_kernel(php_array! {
        "allowed_types" => php_array!["application/pdf"],
        "uploaders" => php_array! {
            "unrestricted" => php_array! { "allowed_types" => PhpArray::new() },
        },
    });
    let uploader = named_uploader(&kernel, "unrestricted");
    assert_eq!(uploader.get_config().allowed_types, Vec::<String>::new());
}

#[rstest]
fn testNamedUploaderAcceptsAllSupportedOptions() {
    let media = php_array! {
        "chunk_size" => "1M",
        "max_size" => "10M",
        "allowed_types" => php_array!["image/*"],
        "parallel_chunks" => 2,
        "compression" => false,
    };
    let kernel = boot_kernel(php_array! { "uploaders" => php_array! { "media" => media } });
    let uploader = named_uploader(&kernel, "media");
    assert_eq!(uploader.get_name(), "media");
    let config = uploader.get_config();
    assert_eq!(config.chunk_size, 1024 * 1024);
    assert_eq!(config.max_size, 10 * 1024 * 1024);
    assert_eq!(config.allowed_types, ["image/*"]);

    let pending = uploader
        .initialize_upload(NewUpload {
            filename: b"image.jpg",
            file_size: 1024,
            mime_type: b"image/jpeg",
            ..NewUpload::default()
        })
        .unwrap();
    assert_eq!(pending.parallel, 2);
    assert!(!pending.compression);
}

#[rstest]
fn testFlysystemRequiresAnExplicitService() {
    assert_invalid_configuration(
        php_array! { "storage" => "flysystem" },
        "no \"flysystem_service\" was configured",
    );
}

#[rstest]
fn testFlysystemUsesTheConfiguredService() {
    let config = php_array! { "storage" => "flysystem", "flysystem_service" => "test.flysystem" };
    let directory = temp_dir().join(format!("ux_upload_bundle_fs_{}", random_id()));
    let directory = directory.to_str().unwrap().replace('\\', "/");
    let options = ExtensionOptions {
        config,
        configure_services: Some(Box::new(move |container| {
            let _filesystem = container
                .services()?
                .set(Some("test.flysystem"), Some(FILESYSTEM))?
                .args(php_array![directory.as_str()])?
                .public();
            Ok(())
        })),
        security_bundle: false,
    };
    let kernel = boot(TestKernel::Extension(options)).unwrap();
    let storage = kernel.get(STORAGE_INTERFACE);
    assert_eq!(class(&storage), FLYSYSTEM_STORAGE);
    assert_same(storage, kernel.get(PRUNABLE_STORAGE_INTERFACE));
}

#[rstest]
fn testConfiguredFormTokenTtlIsApplied() {
    let kernel = boot_kernel(php_array! { "form_token_ttl" => 120 });
    let upload = UploadedFileFactory::default()
        .create(
            storage_of(&kernel.get(STORAGE_INTERFACE)),
            UploadedFileFactory::DEFAULT_CONTENT.as_ref(),
        )
        .unwrap();
    let handler = kernel.get("test.upload_token_handler");
    let handler = service_of::<UploadTokenHandler>(&handler).unwrap();
    let before = clock::time();
    let token = handler.generate(&upload, None).unwrap();

    let payload = vars::parse_str(token.as_bytes());
    let time = |key: &str| text(Some(&field(&payload, key))).parse::<i64>().unwrap();
    assert!((before + 118..=clock::time() + 120).contains(&time("x")));
    assert_eq!(time("e"), upload.get_expires_at().timestamp());
}

#[rstest]
fn testConfiguredRateLimiterThrottlesInitialization() {
    let kernel = boot_kernel(php_array! {
        "rate_limiter" => "limiter.ux_upload_init",
        "allow_anonymous" => true,
    });
    let session = new_session();
    let token = csrf_token(&kernel, &session);
    let status = || {
        init(
            &kernel,
            &init_request(&token, &session, Some("203.0.113.7")),
        )
    };
    assert_eq!(status(), 200);
    assert_eq!(status(), 429);
}

#[rstest]
fn testCleanupCommandIsRegisteredWhenConsoleIsInstalled() {
    let command = boot_kernel(PhpArray::new()).get("test.cleanup_command");
    assert_eq!(class(&command), cleanup_command::CLASS);
}

#[rstest]
fn testBundlePathPointsToThePackageRoot() {
    let path = UxUploadBundle::bundle().get_path();
    assert_eq!(path, format!("vendor://{DIR}"));
}
