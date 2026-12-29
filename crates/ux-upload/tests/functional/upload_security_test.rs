//! Port of `UploadSecurityTest`.
//!
//! Upstream: symfony/ux-upload tests/Functional/UploadSecurityTest.php

use std::sync::Arc;

use php_value::{Key, PhpArray, Value, clock, php_array, vars};
use rstest::rstest;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_dom_crawler::Crawler;
use symfony_http_foundation::uri_signer::{Expiration, UriSigner};
use symfony_http_kernel::services::UriSignerObject;
use symfony_ux_upload::dependency_injection::service_objects::{
    STORAGE_INTERFACE, UPLOAD_TOKEN_HANDLER, service_of, storage_of,
};
use symfony_ux_upload::security::UploadContext;
use symfony_ux_upload::test::UploadedFileFactory;
use symfony_ux_upload::token::UploadTokenHandler;

use super::{FileToSend, Tokens, UploadClient, string, upload_value};
use crate::helpers::{VALID_IMAGE, assert_same, query, signed_query};

const INVALID_REFERENCE: &str = "The uploaded file reference is invalid or has expired.";

const CV: FileToSend<'_> = FileToSend {
    name: "cv.txt",
    mime_type: "text/plain",
    content: b"data",
};

fn signer(client: &UploadClient) -> Arc<UriSigner> {
    let signer = initialize_lazy_object(&client.service("uri_signer")).unwrap();
    UriSignerObject::of(&signer).unwrap()
}

/// Uploads `CV` for the field `document`.
fn upload(client: &UploadClient, page: &Crawler) -> String {
    let answer = client.direct_upload(page, "document", &CV);
    client.assert_status(200);
    string(&answer, "token")
}

/// Starts the upload of a text file of 4 bytes for the field `document`.
fn init(client: &UploadClient, page: &Crawler, filename: &str) -> PhpArray {
    let tokens = Tokens::of(page, "document");
    let answer = client.json(
        "POST",
        "/_ux/upload/init",
        Some(&tokens.csrf),
        php_array! {
            "filename" => filename,
            "fileSize" => 4,
            "mimeType" => "text/plain",
            "policyToken" => tokens.policy.as_str(),
        },
    );
    client.assert_status(200);
    answer
}

fn parse(query: &str) -> PhpArray {
    vars::parse_str(query.as_bytes())
}

fn expire(client: &UploadClient, token: &str) -> String {
    let mut payload = parse(token);
    payload.remove(&Key::from("_hash"));
    payload.remove(&Key::from("_expiration"));
    let expires_at = clock::time() - 10;
    payload.insert("x", Value::from(expires_at.to_string()));
    let token = signed_query(&signer(client), &query(&payload), expires_at);
    String::from_utf8(token).unwrap()
}

/// Another character than `character`.
const fn other_than(character: char) -> char {
    if character == 'A' { 'B' } else { 'A' }
}

fn alter_last_character(value: &str) -> String {
    let mut altered = value.to_owned();
    let last = altered.pop().unwrap();
    altered.push(other_than(last));
    altered
}

fn alter_signature(signed: &str) -> String {
    let (before, hash) = signed.split_once("_hash=").unwrap();
    let mut characters = hash.chars();
    let first = other_than(characters.next().unwrap());
    format!("{before}_hash={first}{}", characters.as_str())
}

/// The text of the first error of the field.
fn error_of(page: &Crawler, name: &str) -> String {
    page.filter(&format!("#profile_{name}_error1"))
        .unwrap()
        .text(None, true)
        .unwrap()
}

#[derive(Clone, Copy)]
enum ForgedValue {
    TamperedPayload,
    TamperedSignature,
    Expired,
    AnotherField,
    AnotherUploader,
    ResumeToken,
    PolicyToken,
}

impl ForgedValue {
    fn token(self, client: &UploadClient, page: &Crawler) -> String {
        match self {
            Self::TamperedPayload => upload(client, page).replace("f=cv.txt", "f=cw.txt"),
            Self::TamperedSignature => alter_signature(&upload(client, page)),
            Self::Expired => expire(client, &upload(client, page)),
            Self::AnotherField => string(&client.direct_upload(page, "attachment", &CV), "token"),
            Self::AnotherUploader => {
                let handler = client.service(UPLOAD_TOKEN_HANDLER);
                let factory = UploadedFileFactory {
                    uploader: "avatar".to_owned(),
                    field_name: Some("profile.document".to_owned()),
                    ..UploadedFileFactory::default()
                };
                let storage = storage_of(&client.service(STORAGE_INTERFACE));
                let upload = factory
                    .create(storage, UploadedFileFactory::DEFAULT_CONTENT.as_ref())
                    .unwrap();
                let context = UploadContext::new(None, None, Some("profile.document"));
                service_of::<UploadTokenHandler>(&handler)
                    .unwrap()
                    .generate(&upload, Some(&context))
                    .unwrap()
            }
            Self::ResumeToken => string(&init(client, page, "cv.txt"), "resumeToken"),
            Self::PolicyToken => Tokens::of(page, "document").policy,
        }
    }
}

#[rstest]
#[case::payload_changed_by_one_character(ForgedValue::TamperedPayload)]
#[case::signature_changed_by_one_character(ForgedValue::TamperedSignature)]
#[case::expired_token(ForgedValue::Expired)]
#[case::token_issued_for_another_field_of_the_form(ForgedValue::AnotherField)]
#[case::token_issued_for_another_uploader(ForgedValue::AnotherUploader)]
#[case::resume_token_instead_of_an_upload_token(ForgedValue::ResumeToken)]
#[case::form_policy_instead_of_an_upload_token(ForgedValue::PolicyToken)]
fn testFormRejectsAForgedUploadedFileToken(#[case] forgery: ForgedValue) {
    let client = UploadClient::new();
    let page = client.profile_page();
    let document = upload_value(&forgery.token(&client, &page));

    let values = [("age", "30"), ("document", document.as_str())];
    let response = client.submit_profile_form(&page, &values);

    client.assert_status(422);
    assert_eq!(error_of(&response, "document"), INVALID_REFERENCE);
}

#[rstest]
fn testUploadedFileOfOneOwnerIsRejectedForAnother() {
    let client = UploadClient::new();
    client.set_owner("alice");
    let page = client.profile_page();
    let document = upload_value(&upload(&client, &page));
    let values = [("age", "30"), ("document", document.as_str())];

    client.set_owner("bob");
    let response = client.submit_profile_form(&page, &values);
    client.assert_status(422);
    assert_eq!(error_of(&response, "document"), INVALID_REFERENCE);

    client.set_owner("alice");
    client.submit_profile_form(&page, &values);
    client.assert_status(200);
}

#[derive(Clone, Copy)]
enum ForgedUrl {
    TamperedSignature,
    TamperedUploadId,
    Expired,
    AnotherUpload,
}

impl ForgedUrl {
    /// The forged form of the URL of the upload `first`.
    fn url(self, client: &UploadClient, url: &str, first: &str, second: &str) -> String {
        let (address, query) = url.split_once('?').expect("the URL has a query");
        match self {
            Self::TamperedSignature => alter_signature(url),
            Self::TamperedUploadId => format!("{}?{query}", alter_last_character(address)),
            Self::Expired => {
                let expiration = Expiration::Timestamp(clock::time() - 10);
                let signed = signer(client)
                    .sign(address.as_bytes(), Some(&expiration), None)
                    .unwrap();
                signed.to_string_lossy().into_owned()
            }
            Self::AnotherUpload => format!("{}?{query}", address.replace(first, second)),
        }
    }
}

#[rstest]
#[case::signature_changed_by_one_character(ForgedUrl::TamperedSignature)]
#[case::upload_id_changed_under_the_original_signature(ForgedUrl::TamperedUploadId)]
#[case::expired_url(ForgedUrl::Expired)]
#[case::signed_url_of_upload_a_aimed_at_upload_b(ForgedUrl::AnotherUpload)]
fn testSignedChunkUrlCannotBeForged(#[case] forgery: ForgedUrl) {
    let client = UploadClient::new();
    let page = client.profile_page();
    let csrf = Tokens::of(&page, "document").csrf;
    let first = init(&client, &page, "a.txt");
    let second = init(&client, &page, "b.txt");
    let ids = [&first, &second].map(|upload| string(upload, "uploadId"));
    let storage = storage_of(&client.service(STORAGE_INTERFACE)).unwrap();
    let sessions = ids.each_ref().map(|id| storage.get_metadata(id).unwrap());
    assert!(sessions.iter().all(Option::is_some));

    let url = forgery.url(&client, &string(&first, "uploadUrl"), &ids[0], &ids[1]);
    let options = RequestOptions {
        server: php_array! {
            "HTTP_X_CSRF_TOKEN" => csrf,
            "HTTP_X_CHUNK_INDEX" => "0",
        },
        content: Some("evil".into()),
        ..RequestOptions::default()
    };
    client.request("PUT", &url, options);

    client.assert_status(403);
    let error = php_array! { "error" => "Invalid or expired signature" };
    assert_same(error, client.decode());
    for (id, metadata) in ids.iter().zip(sessions) {
        assert_eq!(storage.list_chunks(id).unwrap(), Vec::<i64>::new());
        assert_eq!(storage.get_metadata(id).unwrap(), metadata);
    }
}

#[rstest]
#[case::another_owner(Some("bob"), "document")]
#[case::an_anonymous_visitor(None, "document")]
#[case::the_same_owner_on_another_field(Some("alice"), "attachment")]
fn testResumeTokenIsRefusedOutsideItsContextWithoutDisclosingTheSession(
    #[case] owner: Option<&str>,
    #[case] field_name: &str,
) {
    let client = UploadClient::new();
    client.set_owner("alice");
    let page = client.profile_page();
    let resume_token = string(&init(&client, &page, "private.txt"), "resumeToken");
    let resume = |field_name: &str| {
        let tokens = Tokens::of(&page, field_name);
        client.json(
            "POST",
            "/_ux/upload/resume",
            Some(&tokens.csrf),
            php_array! {
                "resumeToken" => resume_token.as_str(),
                "policyToken" => tokens.policy.as_str(),
            },
        )
    };

    client.set_owner(owner.unwrap_or_default());
    let answer = resume(field_name);
    client.assert_status(403);
    let error = php_array! { "error" => "Invalid or expired resume token" };
    assert_same(error, answer);

    client.set_owner("alice");
    resume("document");
    client.assert_status(200);
}

#[rstest]
#[case::maximum_size_raised("s", "104857600", "large.png", 2048, "image/png")]
#[case::allowed_types_widened("t", "", "notes.txt", 512, "text/plain")]
fn testAlteredFormPolicyIsRefused(
    #[case] key: &str,
    #[case] change: &str,
    #[case] filename: &str,
    #[case] size: usize,
    #[case] mime_type: &str,
) {
    let client = UploadClient::new();
    let page = client.profile_page();
    let tokens = Tokens::of(&page, "avatar");
    let mut policy = parse(&tokens.policy);
    policy.insert(key, Value::from(change));
    let altered = query(&policy);
    assert_ne!(altered, tokens.policy);

    let error = php_array! { "error" => "Invalid or expired upload policy" };
    let parameters = php_array! {
        "filename" => filename,
        "fileSize" => i64::try_from(size).unwrap(),
        "mimeType" => mime_type,
        "policyToken" => altered,
    };
    let answer = client.json(
        "POST",
        "/_ux/upload/init",
        Some(&tokens.csrf),
        parameters.clone(),
    );
    client.assert_status(403);
    assert_same(error.clone(), answer);

    let file = FileToSend {
        name: filename,
        mime_type,
        content: &vec![b'x'; size],
    };
    client.send_file(parameters, &file, Some(&tokens.csrf));
    client.assert_status(403);
    assert_same(error, client.decode());
}

#[rstest]
#[case::file_outside_the_field_limits("notes.txt", "text/plain", &[b'x'; 2048])]
#[case::file_within_the_field_limits("avatar.png", "image/png", VALID_IMAGE)]
fn testUploadMadeWithoutTheFieldPolicyIsRejectedByThatField(
    #[case] filename: &str,
    #[case] mime_type: &str,
    #[case] content: &[u8],
) {
    let client = UploadClient::new();
    let page = client.profile_page();
    let file = FileToSend {
        name: filename,
        mime_type,
        content,
    };
    let parameters = php_array! {
        "filename" => filename,
        "fileSize" => file.size(),
        "mimeType" => mime_type,
    };
    client.send_file(parameters, &file, Some(&Tokens::of(&page, "avatar").csrf));
    client.assert_status(200);
    let avatar = upload_value(&string(&client.decode(), "token"));
    let document = upload_value(&upload(&client, &page));

    let values = [
        ("age", "30"),
        ("document", document.as_str()),
        ("avatar", avatar.as_str()),
    ];
    let response = client.submit_profile_form(&page, &values);

    client.assert_status(422);
    assert_eq!(error_of(&response, "avatar"), INVALID_REFERENCE);
    let errors = response.filter("#profile_document_error1").unwrap();
    assert_eq!(errors.count(), 0);
}
