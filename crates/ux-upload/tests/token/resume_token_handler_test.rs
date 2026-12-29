//! Port of `ResumeTokenHandlerTest`.
//!
//! Upstream: symfony/ux-upload tests/Token/ResumeTokenHandlerTest.php

use php_value::clock::time;
use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_ux_upload::security::UploadContext;
use symfony_ux_upload::token::ResumeTokenHandler;

use crate::helpers::{query, signed_query, uri_signer};

fn handler(ttl: i64) -> ResumeTokenHandler {
    ResumeTokenHandler::new(uri_signer("secret"), ttl)
}

fn context(owner: &str, tenant: &str, field: &str) -> UploadContext {
    UploadContext::new(Some(owner), Some(tenant), Some(field))
}

fn payload(kind: Option<&str>, upload_id: &str, expires_at: i64) -> PhpArray {
    let mut payload = PhpArray::new();
    if let Some(kind) = kind {
        payload.insert("k", kind.into());
    }
    for (key, value) in php_array! {
        "i" => upload_id,
        "o" => "owner-a",
        "t" => "tenant-a",
        "f" => "field-a",
        "e" => expires_at,
    }
    .iter()
    {
        payload.insert(key.clone(), value.clone());
    }
    payload
}

#[rstest]
fn testTokenIsBoundToOwnerAndExpiry() {
    let handler_ = handler(ResumeTokenHandler::DEFAULT_TTL);
    let owner = context("owner-a", "tenant-a", "field-a");
    let token = handler_.generate("upload-1", &owner).unwrap();

    let resolve =
        |token: &str, context: &UploadContext| handler_.resolve(token.as_bytes(), context).unwrap();
    assert_eq!(resolve(&token, &owner).as_deref(), Some("upload-1"));
    assert_eq!(
        resolve(&token, &context("owner-b", "tenant-a", "field-a")),
        None
    );
    assert_eq!(
        resolve(&token, &context("owner-a", "tenant-b", "field-a")),
        None
    );
    assert_eq!(
        resolve(&token, &context("owner-a", "tenant-a", "field-b")),
        None
    );

    let anonymous = UploadContext::default();
    let expired = handler(-1).generate("upload-1", &anonymous).unwrap();
    let expired = handler(-1).resolve(expired.as_bytes(), &anonymous);
    assert_eq!(expired.unwrap(), None);
    assert_eq!(resolve("", &anonymous), None);
    assert_eq!(resolve(&"a".repeat(4097), &anonymous), None);
}

#[rstest]
fn testResolveRejectsAValidPayloadSignedAsAnotherTokenKind() {
    let context = context("owner-a", "tenant-a", "field-a");
    let expires_at = time() + 3600;
    let resolve = |kind| {
        let query = query(&payload(kind, "upload-1", expires_at));
        let token = signed_query(&uri_signer("secret"), &query, expires_at);
        let handler = handler(ResumeTokenHandler::DEFAULT_TTL);
        handler.resolve(&token, &context).unwrap()
    };

    assert_eq!(resolve(Some("r")).as_deref(), Some("upload-1"));
    assert_eq!(resolve(Some("u")), None);
    assert_eq!(resolve(Some("p")), None);
    assert_eq!(resolve(None), None);
}

#[rstest]
fn testResolveRejectsATokenThatIsNotInTheFormItWasIssued() {
    let handler = handler(ResumeTokenHandler::DEFAULT_TTL);
    let context = context("owner-a", "tenant-a", "field-a");
    let token = handler.generate("upload-1", &context).unwrap();
    let edited = query(&payload(Some("r"), "upload-2", time() + 3600));

    for token in [
        format!("{edited}&\0{}", &token[1..]),
        format!("{edited}&{token}"),
        format!("{token}&"),
    ] {
        assert_eq!(handler.resolve(token.as_bytes(), &context).unwrap(), None);
    }
}
