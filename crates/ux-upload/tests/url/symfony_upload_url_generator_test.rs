//! Port of `SymfonyUploadUrlGeneratorTest`.
//!
//! Upstream: symfony/ux-upload tests/Url/SymfonyUploadUrlGeneratorTest.php

use std::sync::Arc;

use php_value::clock::time;
use php_value::ops::to_int;
use php_value::{Key, PhpArray};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::uri_signer::Expiration;
use symfony_ux_upload::exception::Result;
use symfony_ux_upload::url::{SymfonyUploadUrlGenerator, UploadUrlGeneratorInterface as _};

use crate::helpers::{StubUrlGenerator, text, uri_signer};

fn generator(signature_expiry: i64) -> Result<SymfonyUploadUrlGenerator> {
    let url_generator = StubUrlGenerator(|_: &str, parameters: &_| {
        let upload_id = text(PhpArray::get(parameters, &Key::from("uploadId")));
        format!("http://localhost/upload/{upload_id}")
    });
    let signer = uri_signer("test-secret-key");
    SymfonyUploadUrlGenerator::new(Arc::new(url_generator), signer, signature_expiry)
}

/// `$generator->verifyRequest(Request::create($url))`.
fn is_verified(url: &str) -> bool {
    let mut request = Request::create(url).unwrap();
    generator(3600)
        .unwrap()
        .verify_request(&mut request)
        .unwrap()
}

fn upload_url(upload_id: &str) -> String {
    let generator = generator(SymfonyUploadUrlGenerator::DEFAULT_SIGNATURE_EXPIRY).unwrap();
    generator.generate_upload_url(upload_id).unwrap()
}

#[rstest]
fn testRejectsNonPositiveSignatureExpiry() {
    let error = generator(0).unwrap_err();
    assert_eq!(
        error.class(),
        Some("Symfony\\UX\\Upload\\Exception\\InvalidArgumentException")
    );
}

#[rstest]
fn testGeneratedUrlIsVerifiable() {
    assert!(is_verified(&upload_url("upload-verify")));
}

#[rstest]
fn testVerifyRequestRejectsTamperedUrl() {
    let url = upload_url("upload-tamper").replace("_expiration=", "extra=1&_expiration=");
    assert!(!is_verified(&url));
}

#[rstest]
fn testVerifyRequestRejectsExpiredUrl() {
    let expiration = Expiration::Timestamp(time() - 1);
    let url = uri_signer("test-secret-key")
        .sign(
            b"http://localhost/upload/upload-expired",
            Some(&expiration),
            None,
        )
        .unwrap();
    assert!(!is_verified(&url.to_string_lossy()));
}

#[rstest]
fn testVerifyRequestRejectsUnsignedUrl() {
    let expires_at = time() + 3600;
    let url = format!("http://localhost/upload/upload-123?_expiration={expires_at}");
    assert!(!is_verified(&url));
}

#[rstest]
fn testUrlDoesNotExposeUploadMetadata() {
    let request = Request::create(upload_url("upload-special")).unwrap();
    let query = request.query().all().clone();
    let names: Vec<_> = query.keys().map(|key| key.bytes().into_owned()).collect();
    assert_eq!(names, [&b"_expiration"[..], b"_hash"]);
}

#[rstest]
fn testDefaultSignatureExpiryIsOneHour() {
    let request = Request::create(upload_url("upload-default")).unwrap();
    let query = request.query().all().clone();
    let expires = query.get(&Key::from("_expiration")).map(to_int);

    // Should be approximately 1 hour in the future
    let expires = expires.expect("_expiration");
    assert!(expires > time() + 3500);
    assert!(expires < time() + 3700);
}
