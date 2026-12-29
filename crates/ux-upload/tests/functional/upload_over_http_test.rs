//! Port of `UploadOverHttpTest`.
//!
//! Upstream: symfony/ux-upload tests/Functional/UploadOverHttpTest.php

use php_value::random::random_bytes;
use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_dom_crawler::Crawler;
use symfony_ux_upload::dependency_injection::service_objects::{
    STORAGE_INTERFACE, UPLOAD_TOKEN_HANDLER, service_of, storage_of,
};
use symfony_ux_upload::security::UploadContext;
use symfony_ux_upload::token::UploadTokenHandler;

use super::{
    FileToSend, Tokens, UploadClient, kept_value, profile_form, string, upload_to, upload_value,
};
use crate::helpers::{assert_same, field, hash, json};

const fn text_file<'a>(name: &'a str, content: &'a [u8]) -> FileToSend<'a> {
    FileToSend {
        name,
        mime_type: "text/plain",
        content,
    }
}

/// What the application answers for a valid form.
fn answer(age: i64, filename: &str, content: &[u8]) -> PhpArray {
    php_array! {
        "age" => age,
        "filename" => filename,
        "size" => i64::try_from(content.len()).unwrap(),
        "sha256" => hash("sha256", content),
    }
}

fn anonymous_disabled() -> UploadClient {
    UploadClient::with_options(&php_array! { "environment" => "anonymous_disabled" })
}

fn submit_profile(client: &UploadClient, page: &Crawler, age: &str, token: &str) -> PhpArray {
    let document = upload_value(token);
    client.submit_profile_form(page, &[("age", age), ("document", &document)]);
    client.assert_status(200);
    client.decode()
}

#[rstest]
fn testDirectUploadTokenReachesTheApplicationControllerWithTheExactBytes() {
    let client = UploadClient::new();
    let page = client.profile_page();
    let content = b"direct\0bytes";

    let upload = client.direct_upload(&page, "document", &text_file("notes.txt", content));
    let result = submit_profile(&client, &page, "30", &string(&upload, "token"));

    assert_same(answer(30, "notes.txt", content), result);
}

#[rstest]
fn testChunkedUploadOverSignedUrlsReachesTheApplicationController() {
    let client = UploadClient::new();
    let page = client.profile_page();
    let tokens = Tokens::of(&page, "document");
    let content = random_bytes(100 * 1024).unwrap();

    let init = client.json(
        "POST",
        "/_ux/upload/init",
        Some(&tokens.csrf),
        php_array! {
            "filename" => "large.bin",
            "fileSize" => 100 * 1024,
            "mimeType" => "application/octet-stream",
            "policyToken" => tokens.policy.as_str(),
        },
    );
    client.assert_status(200);
    let Value::Array(config) = field(&init, "config") else {
        panic!("no configuration");
    };
    assert_same(2, field(&config, "totalChunks"));
    let url = string(&init, "uploadUrl");

    for (index, chunk) in content.chunks(64 * 1024).enumerate() {
        let options = RequestOptions {
            server: php_array! {
                "HTTP_X_CSRF_TOKEN" => tokens.csrf.as_str(),
                "HTTP_X_CHUNK_INDEX" => index.to_string(),
            },
            content: Some(chunk.into()),
            ..RequestOptions::default()
        };
        client.request("PUT", &url, options);
        client.assert_status(200);
    }

    let options = RequestOptions {
        server: php_array! { "HTTP_X_CSRF_TOKEN" => tokens.csrf.as_str() },
        ..RequestOptions::default()
    };
    client.request("POST", &url, options);
    client.assert_status(200);
    let token = string(&client.decode(), "token");

    let result = submit_profile(&client, &page, "41", &token);
    assert_same(answer(41, "large.bin", &content), result);
}

#[rstest]
fn testUploadedFileSurvivesAnInvalidSubmissionWithoutANewTransfer() {
    let client = UploadClient::new();
    let page = client.profile_page();
    let content = b"kept across validation errors";
    let upload = client.direct_upload(&page, "document", &text_file("cv.txt", content));
    let token = string(&upload, "token");

    let document = upload_value(&token);
    let values = [("age", "not a number"), ("document", document.as_str())];
    let invalid = client.submit_profile_form(&page, &values);
    client.assert_status(422);

    let kept = kept_value(&invalid);
    assert_eq!(string(&json(&kept), "token"), token);

    client.submit_profile_form(&invalid, &[("age", "28"), ("document", &kept)]);
    client.assert_status(200);
    assert_same(answer(28, "cv.txt", content), client.decode());
}

#[rstest]
fn testAFormSubmittedWithoutJavaScriptReachesTheApplicationController() {
    let client = UploadClient::new();
    let page = client.profile_page();
    let content = format!(
        "native\0bytes, longer than one 64 KiB chunk: {}",
        "x".repeat(70_000)
    );
    let path = client.path(content.as_bytes());

    let form = page.filter("form[name=\"profile\"]").unwrap();
    let encoding = form.attr("enctype", None).unwrap();
    assert_eq!(encoding.as_deref(), Some("multipart/form-data"));
    let mut form = profile_form(&page);
    form.offset_set("profile[age]", &Value::from("30")).unwrap();
    upload_to(&mut form, "profile[document]", &path);
    client.submit(form);

    client.assert_status(200);
    let name = path.rsplit(['/', '\\']).next().unwrap();
    assert_same(answer(30, name, content.as_bytes()), client.decode());
}

#[rstest]
fn testAFileSubmittedWithoutJavaScriptIsNotAskedAgainAfterAnInvalidSubmission() {
    let client = UploadClient::new();
    let page = client.profile_page();
    let content = b"kept without JavaScript";
    let path = client.path(content);

    let mut form = profile_form(&page);
    form.offset_set("profile[age]", &Value::from("not a number"))
        .unwrap();
    upload_to(&mut form, "profile[document]", &path);
    let invalid = client.submit(form);
    client.assert_status(422);

    let kept = kept_value(&invalid);
    assert!(!client.content().contains(&path));
    assert_ne!(string(&json(&kept), "token"), "");

    client.submit_profile_form(&invalid, &[("age", "28"), ("document", &kept)]);
    client.assert_status(200);
    let result = client.decode();
    assert_same(28, field(&result, "age"));
    assert_same(
        i64::try_from(content.len()).unwrap(),
        field(&result, "size"),
    );
}

#[rstest]
fn testAFileSubmittedWithoutJavaScriptIsRefusedWhenAnonymousUploadsAreDisabled() {
    let client = anonymous_disabled();
    let page = client.profile_page();
    let mut form = profile_form(&page);
    form.offset_set("profile[age]", &Value::from("30")).unwrap();
    upload_to(&mut form, "profile[document]", &client.path(b"data"));
    client.submit(form);
    client.assert_status(422);
}

#[rstest]
fn testUploadMutationsRequireTheCsrfToken() {
    let client = UploadClient::new();
    let page = client.profile_page();
    let tokens = Tokens::of(&page, "document");
    let init = php_array! {
        "filename" => "notes.txt",
        "fileSize" => 4,
        "mimeType" => "text/plain",
        "policyToken" => tokens.policy.as_str(),
    };

    let answer = client.json("POST", "/_ux/upload/init", None, init.clone());
    client.assert_status(403);
    assert_same(php_array! { "error" => "Invalid CSRF token" }, answer);

    client.json(
        "POST",
        "/_ux/upload/init",
        Some("forged-token"),
        init.clone(),
    );
    client.assert_status(403);

    let parameters = php_array! {
        "filename" => "notes.txt",
        "fileSize" => 4,
        "mimeType" => "text/plain",
    };
    client.send_file(parameters, &text_file("notes.txt", b"data"), None);
    client.assert_status(403);

    client.json("POST", "/_ux/upload/init", Some(&tokens.csrf), init);
    client.assert_status(200);
}

#[rstest]
fn testAnonymousUploadsAreRejectedWhenTheApplicationDoesNotAllowThem() {
    let client = anonymous_disabled();
    let page = client.profile_page();
    let tokens = Tokens::of(&page, "document");
    let error = php_array! { "error" => "Anonymous uploads are disabled" };

    let answer = client.json(
        "POST",
        "/_ux/upload/init",
        Some(&tokens.csrf),
        php_array! {
            "filename" => "notes.txt",
            "fileSize" => 4,
            "mimeType" => "text/plain",
            "policyToken" => tokens.policy.as_str(),
        },
    );
    client.assert_status(403);
    assert_same(error.clone(), answer);

    let answer = client.direct_upload(&page, "document", &text_file("notes.txt", b"data"));
    client.assert_status(403);
    assert_same(error, answer);
}

#[rstest]
fn testNamedUploaderPolicyIsEnforcedOnTheRealRoutes() {
    let client = UploadClient::new();
    let page = client.profile_page();
    let tokens = Tokens::of(&page, "avatar");
    let init = |filename: &str, size: i64, mime_type: &str| {
        client.json(
            "POST",
            "/_ux/upload/init",
            Some(&tokens.csrf),
            php_array! {
                "filename" => filename,
                "fileSize" => size,
                "mimeType" => mime_type,
                "policyToken" => tokens.policy.as_str(),
            },
        )
    };

    let answer = init("notes.txt", 4, "text/plain");
    client.assert_status(400);
    assert!(string(&answer, "error").contains("text/plain"));

    let answer = init("large.png", 2048, "image/png");
    client.assert_status(400);
    assert!(string(&answer, "error").contains("1024 bytes"));

    init("small.png", 512, "image/png");
    client.assert_status(200);
}

#[rstest]
fn testRemovalOverHttpDeletesTheTemporaryObject() {
    let client = UploadClient::new();
    let page = client.profile_page();
    let tokens = Tokens::of(&page, "document");
    let upload = client.direct_upload(&page, "document", &text_file("draft.txt", b"draft"));
    let token = string(&upload, "token");
    let handler = service_of::<UploadTokenHandler>(&client.service(UPLOAD_TOKEN_HANDLER)).unwrap();
    let context = UploadContext::new(None, None, Some("profile.document"));
    let upload = handler
        .resolve(Some(token.as_bytes()), Some(&context))
        .unwrap()
        .unwrap();
    let storage = storage_of(&client.service(STORAGE_INTERFACE)).unwrap();
    assert!(storage.exists(upload.get_storage_path()).unwrap());

    client.json(
        "DELETE",
        "/_ux/upload/remove",
        Some(&tokens.csrf),
        php_array! { "token" => token, "policyToken" => tokens.policy.as_str() },
    );

    client.assert_status(200);
    assert!(!storage.exists(upload.get_storage_path()).unwrap());
    assert_eq!(storage.get_metadata(upload.get_id()).unwrap(), None);
}
