//! Port of `config/services.php`: the services that every application has.
//!
//! Upstream: symfony/ux-upload config/services.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};

use crate::controller::upload_controller::CLASS as UPLOAD_CONTROLLER;
use crate::dependency_injection::service_objects::{
    ANONYMOUS_UPLOAD_CONTEXT_RESOLVER, LOCAL_STORAGE, PRUNABLE_STORAGE_INTERFACE,
    RESUME_TOKEN_HANDLER, STORAGE_INTERFACE, SYMFONY_UPLOAD_URL_GENERATOR,
    UPLOAD_CONTEXT_RESOLVER_INTERFACE, UPLOAD_POLICY_SIGNER, UPLOAD_TOKEN_HANDLER,
    UPLOAD_URL_GENERATOR_INTERFACE, UPLOADED_FILE_ACCESS,
};
use crate::event::UploadAssembledEvent;
use crate::event_listener::file_validation_listener::{
    CLASS as FILE_VALIDATION_LISTENER, FileValidationListener,
};
use crate::form::upload_type::CLASS as UPLOAD_TYPE;
use crate::uploader::{CLASS as UPLOADER, Uploader};
use crate::uploader_interface::CLASS as UPLOADER_INTERFACE;

/// `return static function (ContainerConfigurator $container): void { … }`.
#[expect(clippy::too_many_lines, reason = "one PHP function: the services")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.defaults().private()?;
    let optional = |id: &str| service(id).null_on_invalid();
    services
        .set(Some(UPLOADED_FILE_ACCESS), None)?
        .arg("$storage", service(STORAGE_INTERFACE))?;
    services
        .set(Some("ux_upload.token_handler"), Some(UPLOAD_TOKEN_HANDLER))?
        .arg("$signer", service("uri_signer"))?
        .arg("$access", service(UPLOADED_FILE_ACCESS))?
        .arg(
            "$contextResolver",
            service(UPLOAD_CONTEXT_RESOLVER_INTERFACE),
        )?;
    services
        .set(Some(UPLOAD_POLICY_SIGNER), None)?
        .arg("$signer", service("uri_signer"))?;
    services
        .set(Some(RESUME_TOKEN_HANDLER), None)?
        .arg("$signer", service("uri_signer"))?;
    services.alias(UPLOAD_TOKEN_HANDLER, "ux_upload.token_handler")?;
    services
        .set(
            Some("ux_upload.listener.file_validation"),
            Some(FILE_VALIDATION_LISTENER),
        )?
        .arg("$mimeTypes", service("mime_types"))?
        .arg("$uploaders", service("ux_upload.uploaders"))?
        .arg("$allowedTypes", PhpArray::new())?
        .arg("$maxSize", Uploader::DEFAULT_MAX_SIZE)?
        .arg("$logger", optional("logger"))?
        .tag(
            "kernel.event_listener",
            php_array! {
                "event" => UploadAssembledEvent::CLASS,
                "priority" => FileValidationListener::PRIORITY,
            },
        )?;
    services
        .set(Some(SYMFONY_UPLOAD_URL_GENERATOR), None)?
        .arg("$urlGenerator", service("router"))?
        .arg("$uriSigner", service("uri_signer"))?;
    services
        .set(Some(LOCAL_STORAGE), None)?
        .arg(
            "$directory",
            abstract_arg("storage directory, set in loadExtension()"),
        )?
        .arg(
            "$tempDir",
            abstract_arg("temp directory, set in loadExtension()"),
        )?;
    services.set(Some(ANONYMOUS_UPLOAD_CONTEXT_RESOLVER), None)?;
    services
        .set(Some(UPLOADER), None)?
        .arg("$storage", service(STORAGE_INTERFACE))?
        .arg("$urlGenerator", service(UPLOAD_URL_GENERATOR_INTERFACE))?
        .arg("$dispatcher", service("event_dispatcher"))?
        .arg("$lockFactory", service("lock.factory"))?
        .arg("$uploadedFileAccess", service(UPLOADED_FILE_ACCESS))?;
    services
        .set(Some("ux_upload.form.upload_type"), Some(UPLOAD_TYPE))?
        .arg("$urlGenerator", service("router"))?
        .arg("$tokenHandler", service("ux_upload.token_handler"))?
        .arg("$uploaders", service("ux_upload.uploaders"))?
        .arg("$translator", optional("translator"))?
        .arg("$csrfTokenManager", optional("security.csrf.token_manager"))?
        .arg("$policySigner", service(UPLOAD_POLICY_SIGNER))?
        .arg(
            "$contextResolver",
            service(UPLOAD_CONTEXT_RESOLVER_INTERFACE),
        )?
        .tag("form.type", PhpArray::new())?;
    services
        .set(Some("ux_upload.controller.upload"), Some(UPLOAD_CONTROLLER))?
        .arg("$uploader", service(UPLOADER_INTERFACE))?
        .arg("$urlGenerator", service(UPLOAD_URL_GENERATOR_INTERFACE))?
        .arg("$tokenHandler", service("ux_upload.token_handler"))?
        .arg("$storage", service(STORAGE_INTERFACE))?
        .arg("$uploaders", service("ux_upload.uploaders"))?
        .arg("$logger", optional("logger"))?
        .arg("$csrfTokenManager", optional("security.csrf.token_manager"))?
        .arg(
            "$contextResolver",
            service(UPLOAD_CONTEXT_RESOLVER_INTERFACE),
        )?
        .arg("$policySigner", service(UPLOAD_POLICY_SIGNER))?
        .arg("$resumeTokenHandler", service(RESUME_TOKEN_HANDLER))?
        .tag("controller.service_arguments", PhpArray::new())?
        .public()?;
    for (alias, id) in [
        (UPLOAD_URL_GENERATOR_INTERFACE, SYMFONY_UPLOAD_URL_GENERATOR),
        (STORAGE_INTERFACE, LOCAL_STORAGE),
        (PRUNABLE_STORAGE_INTERFACE, LOCAL_STORAGE),
        (
            UPLOAD_CONTEXT_RESOLVER_INTERFACE,
            ANONYMOUS_UPLOAD_CONTEXT_RESOLVER,
        ),
        (UPLOADER_INTERFACE, UPLOADER),
        (UPLOAD_CONTROLLER, "ux_upload.controller.upload"),
    ] {
        drop(services.alias(alias, id)?.public());
    }
    Ok(())
}
