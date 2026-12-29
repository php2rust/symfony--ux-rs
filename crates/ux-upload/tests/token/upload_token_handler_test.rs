//! Port of `UploadTokenHandlerTest`.
//!
//! Upstream: symfony/ux-upload tests/Token/UploadTokenHandlerTest.php

use std::sync::Arc;

use php_value::clock::time;
use php_value::datetime::{DateTimeImmutable, TimeZone};
use php_value::ops::to_int;
use php_value::vars::parse_str;
use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_http_foundation::uri_signer::UriSigner;
use symfony_ux_upload::exception::Result;
use symfony_ux_upload::security::UploadContext;
use symfony_ux_upload::storage::StorageInterface;
use symfony_ux_upload::test::{TestUploadContextResolver, UploadedFileFactory};
use symfony_ux_upload::token::UploadTokenHandler;
use symfony_ux_upload::upload::{UploadedFile, UploadedFileAccess, UploadedFileArguments};

use crate::helpers::{NO_CALLS, StubStorage, hash, query, uri_signer};

fn stub_storage() -> Arc<dyn StorageInterface> {
    Arc::new(StubStorage::default())
}

/// `new UploadTokenHandler(new UriSigner('secret'), $storage)`.
fn handler() -> UploadTokenHandler {
    handler_with(None, None).unwrap()
}

fn handler_with(ttl: Option<i64>, completed_prefix: Option<&str>) -> Result<UploadTokenHandler> {
    let signer = uri_signer("secret");
    UploadTokenHandler::new(signer, stub_storage(), ttl, None, completed_prefix)
}

/// A handler whose resolver gives the context.
fn handler_of(owner: &str, tenant: Option<&str>) -> UploadTokenHandler {
    let context = UploadContext::new(Some(owner), tenant, None);
    let resolver = Arc::new(TestUploadContextResolver::new(context));
    let signer = uri_signer("secret");
    UploadTokenHandler::new(signer, stub_storage(), None, Some(resolver), None).unwrap()
}

fn arguments(owner_id: Option<&str>) -> UploadedFileArguments {
    let now = time();
    let date = |timestamp| DateTimeImmutable::from_timestamp(timestamp, 0, TimeZone::Utc);
    let id = "0123456789abcdef0123456789abcdef";
    UploadedFileArguments {
        id: id.to_owned(),
        uploader: "default".to_owned(),
        path: format!(".tmp/completed/{}-{id}.txt", now + 3600),
        original_name: "document.txt".into(),
        mime_type: "text/plain".into(),
        size: 4,
        created_at: date(now),
        expires_at: date(now + 3600),
        checksum: Some(hash("sha256", b"data")),
        checksum_algorithm: Some("sha256".to_owned()),
        owner_id: owner_id.map(ToOwned::to_owned),
        tenant_id: None,
        field_name: None,
        access: None,
    }
}

fn upload(owner_id: Option<&str>) -> UploadedFile {
    UploadedFile::new(arguments(owner_id)).unwrap()
}

fn owner(owner_id: &str) -> UploadContext {
    UploadContext::new(Some(owner_id), None, None)
}

/// `validPayload()`.
fn valid_payload() -> PhpArray {
    let now = time();
    let id = "a".repeat(32);
    php_array! {
        "k" => "u",
        "i" => id.as_str(),
        "u" => "default",
        "p" => format!(".tmp/completed/{}-{id}.txt", now + 3600),
        "f" => "file.txt",
        "m" => "text/plain",
        "s" => "4",
        "c" => now.to_string(),
        "e" => (now + 3600).to_string(),
        "x" => (now + 3600).to_string(),
    }
}

/// `[...$valid, $key => $value]`.
fn valid_payload_with(key: &str, value: impl Into<Value>) -> PhpArray {
    let mut payload = valid_payload();
    payload.insert(key, value.into());
    payload
}

fn sign_query(signer: &UriSigner, query: &str) -> Vec<u8> {
    let token = signer.sign(format!("?{query}").as_bytes(), None, None);
    token.unwrap().as_bytes()[1..].to_vec()
}

/// `$handler->resolve($this->signPayload($signer, $payload))`.
fn resolve_payload(payload: &PhpArray) -> Option<UploadedFile> {
    let token = sign_query(&uri_signer("secret"), &query(payload));
    handler().resolve(Some(&token), None).unwrap()
}

#[rstest]
fn testResolveHydratesSignedMetadataWithoutReadingStorage() {
    let storage = Arc::new(StubStorage::default());
    let shared: Arc<dyn StorageInterface> = storage.clone();
    let handler = UploadTokenHandler::new(uri_signer("secret"), shared, None, None, None).unwrap();
    let upload = upload(Some("user-1"));

    let context = owner("user-1");
    let token = handler.generate(&upload, Some(&context)).unwrap();
    let resolved = handler.resolve(Some(token.as_bytes()), Some(&context));

    let resolved = resolved.unwrap().unwrap();
    assert_eq!(upload.get_id(), resolved.get_id());
    assert_eq!(upload.get_storage_path(), resolved.get_storage_path());
    assert_eq!(
        upload.get_expires_at().timestamp(),
        resolved.get_expires_at().timestamp()
    );
    assert_eq!(storage.calls(), NO_CALLS);
}

#[rstest]
fn testResolveRejectsTamperingAndAnotherOwner() {
    let handler = handler();
    let context = owner("user-1");
    let token = handler.generate(&upload(Some("user-1")), Some(&context));
    let token = token.unwrap();

    let resolve = |token: &str, context: &UploadContext| {
        handler
            .resolve(Some(token.as_bytes()), Some(context))
            .unwrap()
    };
    assert!(resolve(&format!("{token}tampered"), &context).is_none());
    assert!(resolve(&token, &owner("user-2")).is_none());
}

#[rstest]
fn testLiveTargetReplacesFieldBindingButKeepsIdentityAndUploaderBinding() {
    let handler = handler_of("user-1", Some("tenant-1"));
    let factory = UploadedFileFactory {
        uploader: "avatar".to_owned(),
        owner_id: Some("user-1".to_owned()),
        tenant_id: Some("tenant-1".to_owned()),
        field_name: Some("profile.photo".to_owned()),
        ..UploadedFileFactory::default()
    };
    let upload = factory.create(Some(stub_storage()), b"data").unwrap();
    let context = UploadContext::new(Some("user-1"), Some("tenant-1"), Some("profile.photo"));
    let token = handler.generate(&upload, Some(&context)).unwrap();
    let token = Some(token.as_bytes());

    assert!(handler.resolve(token, None).unwrap().is_none());
    let resolve = |handler: &UploadTokenHandler, uploader| {
        let resolved = handler.resolve_for_live_target(token, Some(uploader), None);
        resolved.unwrap()
    };
    assert!(resolve(&handler, "avatar").is_some());
    assert!(resolve(&handler, "documents").is_none());

    let other_owner = handler_of("user-2", Some("tenant-1"));
    assert!(resolve(&other_owner, "avatar").is_none());
}

#[rstest]
fn testLiveTargetRefusesAnUploadOfNoFieldOrOfAnotherField() {
    let handler = handler_of("user-1", None);
    let token = |field: Option<&str>| {
        let factory = UploadedFileFactory {
            uploader: "avatar".to_owned(),
            owner_id: Some("user-1".to_owned()),
            field_name: field.map(ToOwned::to_owned),
            ..UploadedFileFactory::default()
        };
        let upload = factory.create(Some(stub_storage()), b"data").unwrap();
        let context = UploadContext::new(Some("user-1"), None, field);
        handler.generate(&upload, Some(&context)).unwrap()
    };
    let resolve = |token: &str, field| {
        let token = Some(token.as_bytes());
        let resolved = handler.resolve_for_live_target(token, Some("avatar"), field);
        resolved.unwrap()
    };

    assert!(resolve(&token(None), None).is_none());
    let token = token(Some("profile.photo"));
    assert!(resolve(&token, None).is_some());
    assert!(resolve(&token, Some("profile.photo")).is_some());
    assert!(resolve(&token, Some("profile.banner")).is_none());
}

#[rstest]
fn testTokenExpiryDoesNotReplaceUploadExpiryMetadata() {
    let handler = handler_with(Some(60), None).unwrap();
    let upload = upload(None);

    let token = handler.generate(&upload, None).unwrap();

    let payload = parse_str(token.as_bytes());
    let timestamp = |key: &str| to_int(payload.get(&Key::from(key)).unwrap());
    assert_eq!(upload.get_expires_at().timestamp(), timestamp("e"));
    assert!((time() + 58..=time() + 60).contains(&timestamp("x")));
}

#[rstest]
fn testRejectsUnsafeCompletedPrefix() {
    let error = handler_with(None, Some("../completed")).err();
    let error = error.expect("an exception");
    assert_eq!(error.class(), Some("InvalidArgumentException"));
}

#[rstest]
fn testRejectsNonPositiveTokenTtl() {
    let error = handler_with(Some(0), None).map(drop).unwrap_err();
    assert_eq!(error.class(), Some("InvalidArgumentException"));
    assert!(error.message().contains("greater than zero"), "{error}");
}

#[rstest]
fn testGenerateRejectsAnotherContextAndUnsafePath() {
    let handler = handler();
    let error = handler
        .generate(&upload(Some("user-1")), Some(&owner("user-2")))
        .unwrap_err();
    assert!(
        error.message().contains("another upload context"),
        "{error}"
    );

    let unsafe_upload = UploadedFile::new(UploadedFileArguments {
        path: "application-owned/file.txt".to_owned(),
        ..arguments(None)
    });
    let error = handler.generate(&unsafe_upload.unwrap(), None).unwrap_err();
    assert!(error.message().contains("outside UX Upload"), "{error}");
}

#[rstest]
fn testAcceptsPrebuiltUploadedFileAccess() {
    let access = UploadedFileAccess::new(stub_storage());
    let handler = UploadTokenHandler::new(uri_signer("secret"), access, None, None, None).unwrap();

    let token = handler.generate(&upload(None), None).unwrap();
    assert!(
        handler
            .resolve(Some(token.as_bytes()), None)
            .unwrap()
            .is_some()
    );
}

#[rstest]
fn testResolveRejectsOversizedStructuredAndIncompleteTokens() {
    let resolve = |token: &[u8]| handler().resolve(Some(token), None).unwrap();

    assert!(resolve("a".repeat(8193).as_bytes()).is_none());
    let nested = sign_query(&uri_signer("secret"), "k=u&i[]=nested");
    assert!(resolve(&nested).is_none());
    assert!(resolve_payload(&php_array! { "k" => "u", "i" => "only-id" }).is_none());
}

#[rstest]
fn testResolveRejectsAValidPayloadSignedAsAnotherTokenKind() {
    let mut without_kind = valid_payload();
    without_kind.remove(&Key::from("k"));

    assert!(resolve_payload(&valid_payload_with("k", "p")).is_none());
    assert!(resolve_payload(&valid_payload_with("k", "r")).is_none());
    assert!(resolve_payload(&without_kind).is_none());
}

#[rstest]
fn testResolveRejectsExpiredUnsafeAndPartialChecksumPayloads() {
    let expired = (time() - 1).to_string();

    assert!(resolve_payload(&valid_payload()).is_some());
    assert!(resolve_payload(&valid_payload_with("e", expired)).is_none());
    assert!(resolve_payload(&valid_payload_with("p", "../outside.txt")).is_none());
    assert!(resolve_payload(&valid_payload_with("h", "checksum")).is_none());
}

#[rstest]
fn testResolveRejectsATokenThatIsNotInTheFormItWasIssued() {
    let token = sign_query(&uri_signer("secret"), &query(&valid_payload()));
    let token = String::from_utf8(token).unwrap();
    let path = format!(".tmp/completed/{}-{}.txt", time() + 3600, "b".repeat(32));
    let edited = query(&valid_payload_with("p", path));
    let resolve = |token: &str| handler().resolve(Some(token.as_bytes()), None).unwrap();

    assert!(resolve(&token).is_some());
    assert!(resolve(&format!("{edited}&\0{}", &token[1..])).is_none());
    assert!(resolve(&format!("{edited}&{token}")).is_none());
    assert!(resolve(&format!("{token}&")).is_none());
    assert!(resolve(&token.replace("k=u", "k=%75")).is_none());
}

#[rstest]
fn testResolveRejectsPathsThatDoNotNameAFileBelowThePrefix() {
    for path in [
        ".tmp/completed/",
        ".tmp/completed/.",
        ".tmp/completed//file.txt",
        ".tmp/completed/./file.txt",
        ".tmp/completed/..\\..\\file.txt",
        ".tmp/completed/a\\..\\..\\file.txt",
    ] {
        assert!(
            resolve_payload(&valid_payload_with("p", path)).is_none(),
            "{path}"
        );
    }
    let nested = valid_payload_with("p", ".tmp/completed/nested/file.txt");
    assert!(resolve_payload(&nested).is_some());
}

#[rstest]
fn testResolveRejectsMetadataThatCannotBuildAUploadedFile() {
    let mut payload = valid_payload_with("c", (time() + 7200).to_string());
    payload.insert("e", (time() + 3600).to_string().into());

    assert!(resolve_payload(&payload).is_none());
}
