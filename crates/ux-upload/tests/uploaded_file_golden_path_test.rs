//! Port of `UploadedFileGoldenPathTest`.
//!
//! Upstream: symfony/ux-upload tests/UploadedFileGoldenPathTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_event_dispatcher::EventDispatcher;
use symfony_form::form_factory_interface::FormFactoryInterface as _;
use symfony_form::forms::create_form_factory_builder;
use symfony_form::preloaded_extension::PreloadedExtension;
use symfony_ux_upload::form::UploadType;
use symfony_ux_upload::form::upload_type::{CLASS as UPLOAD_TYPE, UploadTypeArguments};
use symfony_ux_upload::security::{
    AnonymousUploadContextResolver, AnonymousUploads, UploadContext,
};
use symfony_ux_upload::storage::{InMemoryStorage, StorageInterface};
use symfony_ux_upload::token::UploadTokenHandler;
use symfony_ux_upload::upload::UploadedFile;
use symfony_ux_upload::uploader::{Uploader, UploaderOptions};
use symfony_ux_upload::uploader_interface::{ChunkData, NewUpload, UploaderInterface as _};

use crate::helpers::{StubUploadUrlGenerator, StubUrlGenerator, contents, uri_signer};

#[rstest]
fn testAssemblyFormRoundTripAndLazyApplicationRead() {
    let storage: Arc<dyn StorageInterface> = Arc::new(InMemoryStorage::new(None).unwrap());
    let uploader = Uploader::new(
        Arc::clone(&storage),
        Arc::new(StubUploadUrlGenerator("/upload/id")),
        Arc::new(EventDispatcher::new()),
        UploaderOptions::default(),
    )
    .unwrap();
    let context = UploadContext::new(None, None, Some("ux_upload"));
    let new_upload = NewUpload {
        filename: b"document.txt",
        file_size: 4,
        mime_type: b"text/plain",
        context: Some(&context),
        ..NewUpload::default()
    };
    let pending = uploader.initialize_upload(new_upload).unwrap();
    let upload_id = pending.get_id();
    uploader
        .store_chunk(upload_id, 0, ChunkData::new(b"data"))
        .unwrap();
    let completed = uploader.complete_upload(upload_id).unwrap();

    assert!(completed.get_storage_path().starts_with(".tmp/completed/"));

    let handler = UploadTokenHandler::new(uri_signer("secret"), storage, None, None, None).unwrap();
    let token = handler.generate(&completed, Some(&context)).unwrap();
    let router = StubUrlGenerator(|route: &str, _: &_| {
        let is_remove = route == "ux_upload_remove";
        format!("/upload/{}", if is_remove { "remove" } else { "init" })
    });
    let form_type = UploadType::new(UploadTypeArguments {
        url_generator: Arc::new(router),
        token_handler: handler,
        uploaders: None,
        translator: None,
        csrf_token_manager: None,
        policy_signer: None,
        context_resolver: Arc::new(AnonymousUploadContextResolver),
        anonymous_uploads: AnonymousUploads::Denied,
    });
    let extension = PreloadedExtension::new(vec![Arc::new(form_type)], Vec::new(), None);
    let mut builder = create_form_factory_builder();
    builder.add_extension(Arc::new(extension));
    let form = builder
        .get_form_factory()
        .create_named("ux_upload", UPLOAD_TYPE, Value::Null, PhpArray::new())
        .unwrap();
    let submitted = serde_json::json!({ "token": token, "meta": [] }).to_string();
    form.submit(Value::from(submitted), true).unwrap();

    let failure = form.get_transformation_failure();
    assert!(form.is_synchronized(), "{failure:?}");
    let data = form.get_data().unwrap();
    let upload = UploadedFile::of(&data).expect("an uploaded file");
    assert_eq!(upload.get_id(), completed.get_id());
    assert_eq!(contents(&upload.open_stream().unwrap()), b"data");
}
