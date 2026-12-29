//! Port of `FileValidationListenerTest`.
//!
//! Upstream: symfony/ux-upload tests/EventListener/FileValidationListenerTest.php

use std::sync::Arc;

use php_value::clock::time;
use php_value::datetime::{DateTimeImmutable, TimeZone};
use php_value::object::StdClass;
use php_value::path::pathinfo_extension;
use php_value::{PhpArray, Value, php_array};
use psr_log::{ContextValue, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_mime::mime_types::MimeTypes;
use symfony_ux_upload::dependency_injection::service_objects::{
    uploader_locator_of, uploader_value,
};
use symfony_ux_upload::event::UploadAssembledEvent;
use symfony_ux_upload::event_listener::FileValidationListener;
use symfony_ux_upload::event_listener::file_validation_listener::Constraints;
use symfony_ux_upload::exception::Error;
use symfony_ux_upload::storage::{InMemoryStorage, StorageInterface};
use symfony_ux_upload::upload::{UploadedFile, UploadedFileAccess, UploadedFileArguments};
use symfony_ux_upload::uploader_interface::UploaderConfig;

use crate::helpers::{
    NO_CALLS, StubStorage, StubUploader, TestLogger, VALID_IMAGE, assert_exception,
};

/// The arguments of `event()` with a default value.
struct Event<'a> {
    filename: &'a str,
    mime_type: &'a str,
    size: Option<i64>,
    metadata: PhpArray,
}

impl Default for Event<'_> {
    fn default() -> Self {
        Self {
            filename: "notes.txt",
            mime_type: "text/plain",
            size: None,
            metadata: PhpArray::new(),
        }
    }
}

impl Event<'_> {
    /// `event(new InMemoryStorage(), $content, …)`.
    fn with_content(self, content: &[u8]) -> UploadAssembledEvent {
        let storage = Arc::new(InMemoryStorage::new(None).unwrap());
        storage
            .write(&self.path(), content.to_vec().into())
            .unwrap();
        self.of(storage, content)
    }

    fn path(&self) -> String {
        let extension = pathinfo_extension(self.filename.as_bytes());
        let extension = String::from_utf8_lossy(extension).into_owned();
        // An hour that no clock tick changes.
        format!(".tmp/completed/2000000000-{}.{extension}", "b".repeat(32))
    }

    /// `event($storage, $content, …)`.
    fn of(self, storage: Arc<dyn StorageInterface>, content: &[u8]) -> UploadAssembledEvent {
        let date = |timestamp| DateTimeImmutable::from_timestamp(timestamp, 0, TimeZone::Utc);
        let now = time();
        let size = i64::try_from(content.len()).unwrap();
        let upload = UploadedFile::new(UploadedFileArguments {
            id: "b".repeat(32),
            uploader: "default".to_owned(),
            path: self.path(),
            original_name: self.filename.into(),
            mime_type: self.mime_type.into(),
            size: self.size.unwrap_or(size),
            created_at: date(now),
            expires_at: date(now + 3600),
            checksum: None,
            checksum_algorithm: None,
            owner_id: None,
            tenant_id: None,
            field_name: None,
            access: Some(UploadedFileAccess::new(storage)),
        });
        UploadAssembledEvent::new(upload.unwrap(), self.metadata)
    }
}

/// `new ServiceLocator($services)`.
fn locator(services: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    let entries = services.into_iter().map(|(name, service)| {
        let entry = LocatorEntry::new(move |_| Ok(service.clone()));
        (name.to_owned(), entry)
    });
    ServiceLocator::new(entries.collect()).into_value()
}

fn listener(
    allowed_types: &[&str],
    logger: Option<Arc<dyn LoggerInterface>>,
) -> FileValidationListener {
    let constraints = Constraints {
        allowed_types: allowed_types.iter().map(|&name| name.to_owned()).collect(),
        max_size: 0,
    };
    let uploaders = uploader_locator_of(&locator([]));
    FileValidationListener::new(
        MimeTypes::get_default(),
        Some(uploaders),
        constraints,
        logger,
    )
}

/// The listener with a service locator of one uploader.
fn listener_of(name: &'static str, uploader: Value) -> FileValidationListener {
    let uploaders = uploader_locator_of(&locator([(name, uploader)]));
    let constraints = Constraints::default();
    FileValidationListener::new(MimeTypes::get_default(), Some(uploaders), constraints, None)
}

/// The stub of an uploader for text files of at most 3 bytes.
fn small_text_uploader() -> Value {
    let config = UploaderConfig {
        max_size: 3,
        allowed_types: vec!["text/plain".to_owned()],
        chunk_size: 64,
        integrity_algorithm: "sha256".to_owned(),
        compression: false,
    };
    uploader_value("App\\Uploader", Arc::new(StubUploader::new(config)))
}

#[rstest]
#[case::csv_detected_as_text_plain("report.csv", "text/csv", "name,total\nA,1\n")]
#[case::markdown_detected_as_text_plain("README.md", "text/markdown", "# Title\n\nText\n")]
fn testAmbiguousTextDetectionUsesAnExtensionCompatibleAllowedType(
    #[case] filename: &str,
    #[case] declared_mime_type: &str,
    #[case] content: &str,
) {
    let mut event = Event {
        filename,
        mime_type: declared_mime_type,
        metadata: php_array! {
            "policyMaxSize" => 1024,
            "policyAllowedTypes" => PhpArray::list([declared_mime_type.into()]),
        },
        ..Event::default()
    }
    .with_content(content.as_bytes());

    listener(&[], None).invoke(&mut event).unwrap();

    assert_eq!(event.get_upload().get_mime_type(), declared_mime_type);
}

/// A PDF by its name and its declaration.
fn invoice() -> Event<'static> {
    Event {
        filename: "invoice.pdf",
        mime_type: "application/pdf",
        ..Event::default()
    }
}

#[rstest]
fn testPlainTextCannotBecomePdfFromFilenameAndClientDeclaration() {
    let mut event = invoice().with_content(b"This is not a PDF.");

    let result = listener(&["application/pdf"], None).invoke(&mut event);
    assert_exception(result, "ValidationException", "text/plain");

    assert_eq!(event.get_upload().get_mime_type(), "application/pdf");
}

#[rstest]
fn testOctetStreamCannotBecomeImageFromFilenameAndClientDeclaration() {
    let mut event = Event {
        filename: "avatar.png",
        mime_type: "image/png",
        ..Event::default()
    }
    .with_content(b"\x00\x01\x02\x03\x04\x05");

    let result = listener(&["image/png"], None).invoke(&mut event);
    // PHP names "application/octet-stream" here, and the port of the
    // detection "image/g3fax": php2rust/symfony--symfony-rs issue 723.
    assert_exception(result, "ValidationException", "is not allowed");
}

#[rstest]
fn testDetectedPlainTextWinsOverBinaryDeclarationWithoutAllowList() {
    let mut event = invoice().with_content(b"This is not a PDF.");

    listener(&[], None).invoke(&mut event).unwrap();

    assert_eq!(event.get_upload().get_mime_type(), "text/plain");
}

#[rstest]
fn testPolicySizeLimitRejectsBeforeReadingStorage() {
    let storage = Arc::new(StubStorage::default());
    let mut event = Event {
        size: Some(5),
        metadata: php_array! {
            "policyMaxSize" => 4,
            "policyAllowedTypes" => PhpArray::new(),
        },
        ..Event::default()
    }
    .of(storage.clone(), b"data");

    let result = listener(&[], None).invoke(&mut event);

    assert_exception(result, "ValidationException", "exceeds maximum");
    assert_eq!(storage.calls(), NO_CALLS);
}

#[rstest]
fn testStorageInspectionFailureIsLoggedAndWrapped() {
    let storage =
        StubStorage::with_read(|_| Err(Error::thrown("RuntimeException", "backend down")));
    let logger = Arc::new(TestLogger::default());
    let mut event = Event::default().of(storage, b"");

    let error = listener(&[], Some(logger.clone()))
        .invoke(&mut event)
        .unwrap_err();

    let previous = error.previous().map(ToString::to_string);
    assert_eq!(previous.as_deref(), Some("backend down"));
    assert_exception(
        Err::<(), _>(error),
        "ValidationException",
        "Unable to inspect",
    );
    let [(level, _, context)] = &logger.take()[..] else {
        panic!("one record is expected");
    };
    assert_eq!(*level, LogLevel::Error);
    let [
        (_, ContextValue::Exception(exception)),
        (_, ContextValue::String(id)),
    ] = &context[..]
    else {
        panic!("the exception and the id are expected");
    };
    assert_eq!(exception.to_string(), "backend down");
    assert_eq!(*id, "b".repeat(32));
}

#[rstest]
fn testEmptyContentCannotProduceAMimeType() {
    let mut event = Event::default().with_content(b"");
    let result = listener(&[], None).invoke(&mut event);
    assert_exception(result, "ValidationException", "Unable to determine");
}

#[rstest]
fn testDetectedContentWinsOverSpoofedDeclarationWithoutAllowList() {
    let logger = Arc::new(TestLogger::default());
    let mut event = Event {
        filename: "image.png",
        mime_type: "application/pdf",
        ..Event::default()
    }
    .with_content(VALID_IMAGE);

    listener(&[], Some(logger.clone()))
        .invoke(&mut event)
        .unwrap();

    assert_eq!(event.get_upload().get_mime_type(), "image/png");
    assert_eq!(logger.levels(), [LogLevel::Warning]);
}

#[rstest]
fn testWildcardAllowListAcceptsDetectedContent() {
    let mut event = Event {
        filename: "image.png",
        mime_type: "image/png",
        ..Event::default()
    }
    .with_content(VALID_IMAGE);

    listener(&["image/*"], None).invoke(&mut event).unwrap();

    assert_eq!(event.get_upload().get_mime_type(), "image/png");
}

#[rstest]
fn testDisallowedDetectedContentIsRejected() {
    let mut event = Event::default().with_content(b"plain text");
    let result = listener(&["application/pdf"], None).invoke(&mut event);
    assert_exception(result, "ValidationException", "is not allowed");
}

/// An event of 4 bytes for the uploader `name`.
fn event_of_uploader(name: &str) -> UploadAssembledEvent {
    Event {
        size: Some(4),
        metadata: php_array! { "uploader" => name },
        ..Event::default()
    }
    .with_content(b"data")
}

#[rstest]
fn testNamedUploaderConstraintsAreResolvedFromTheLocator() {
    let listener = listener_of("documents", small_text_uploader());
    let result = listener.invoke(&mut event_of_uploader("documents"));
    assert_exception(result, "ValidationException", "3 bytes");
}

#[rstest]
fn testUploaderNamedDefaultIsResolvedFromTheLocator() {
    let listener = listener_of("default", small_text_uploader());
    let result = listener.invoke(&mut event_of_uploader("default"));
    assert_exception(result, "ValidationException", "3 bytes");
}

#[rstest]
fn testRejectsInvalidNamedUploaderService() {
    let listener = listener_of("documents", Value::Object(Arc::new(StdClass::default())));
    let result = listener.invoke(&mut event_of_uploader("documents"));

    let error = result.unwrap_err();
    assert_eq!(error.class(), Some("LogicException"));
    assert!(error.message().contains("must implement"), "{error}");
}
