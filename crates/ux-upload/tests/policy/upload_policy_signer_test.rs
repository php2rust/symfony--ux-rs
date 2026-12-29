//! Port of `UploadPolicySignerTest`.
//!
//! Upstream: symfony/ux-upload tests/Policy/UploadPolicySignerTest.php

use php_value::clock::time;
use php_value::php_array;
use rstest::rstest;
use symfony_ux_upload::policy::UploadPolicySigner;

use crate::helpers::{query, signed_query, uri_signer};

const TTL: i64 = UploadPolicySigner::DEFAULT_TTL;

#[rstest]
fn testResolveRejectsATokenSignedForAnotherType() {
    let uri_signer = uri_signer("secret");

    // Every key a policy needs, a valid signature, the same secret: only the
    // kind differs. Without the discriminator this would resolve.
    let expires_at = time() + 3600;
    let payload = php_array! {
        "k" => "r",
        "u" => "documents",
        "s" => "1000",
        "t" => "",
        "n" => "2",
        "f" => "",
        "e" => expires_at.to_string(),
    };
    let token = signed_query(&uri_signer, &query(&payload), expires_at);

    let signer = UploadPolicySigner::new(uri_signer, TTL);
    assert_eq!(signer.resolve(&token).unwrap(), None);
}

#[rstest]
fn testRoundTrip() {
    let signer = UploadPolicySigner::new(uri_signer("secret"), TTL);
    let types = ["application/pdf".to_owned(), "image/*".to_owned()];
    let token = signer
        .issue("documents", 1000, &types, 2, Some("profile.documents"))
        .unwrap();
    let policy = signer.resolve(token.as_bytes()).unwrap().unwrap();

    assert_eq!(policy.uploader, "documents");
    assert_eq!(policy.max_size, 1000);
    assert!(policy.allows(b"image/png"));
    assert!(!policy.allows(b"text/plain"));
    assert_eq!(policy.max_files, 2);
    assert_eq!(policy.field_name.as_deref(), Some("profile.documents"));
    assert_eq!(policy.get_uploader_name(), "documents");
    assert_eq!(policy.get_max_size(), 1000);
    assert_eq!(policy.get_allowed_types(), types);
    assert_eq!(policy.get_max_files(), 2);
    assert!(policy.get_expires_at() > time());
    assert_eq!(policy.get_field_name(), Some("profile.documents"));
}

#[rstest]
fn testTamperedAndExpiredPoliciesAreRejected() {
    let signer = UploadPolicySigner::new(uri_signer("secret"), TTL);
    assert_eq!(signer.resolve(b"invalid").unwrap(), None);
    let signer = UploadPolicySigner::new(uri_signer("secret"), -1);
    let token = signer.issue("default", 10, &[], 1, None).unwrap();
    assert_eq!(signer.resolve(token.as_bytes()).unwrap(), None);
}

#[rstest]
fn testSignedMalformedPolicyIsRejected() {
    let expires_at = time() + 60;
    let uri_signer = uri_signer("secret");
    let sign = |size: &str| {
        let query = format!("k=p&u=default&{size}=10&t=&n=1&f=&e={expires_at}");
        signed_query(&uri_signer, &query, expires_at)
    };
    let (well_formed, malformed) = (sign("s"), sign("s[]"));
    let signer = UploadPolicySigner::new(uri_signer, TTL);

    assert!(signer.resolve(&well_formed).unwrap().is_some());
    assert_eq!(signer.resolve(&malformed).unwrap(), None);
}

#[rstest]
fn testPolicyThatIsNotInTheFormItWasIssuedIsRejected() {
    let signer = UploadPolicySigner::new(uri_signer("secret"), TTL);
    let types = ["application/pdf".to_owned()];
    let token = signer
        .issue("documents", 1000, &types, 1, Some("profile.documents"))
        .unwrap();
    let edited = query(&php_array! {
        "k" => "p",
        "u" => "documents",
        "s" => 1000,
        "t" => "",
        "n" => 1,
        "f" => "profile.documents",
        "e" => time() + 3600,
    });

    for token in [
        format!("{edited}&\0{}", &token[1..]),
        format!("{edited}&{token}"),
        format!("{token}&"),
    ] {
        assert_eq!(signer.resolve(token.as_bytes()).unwrap(), None);
    }
}
