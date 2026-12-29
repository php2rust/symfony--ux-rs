//! Port of `UploadControllerTest`.
//!
//! Upstream: symfony/ux-upload tests/Controller/UploadControllerTest.php

use std::collections::HashMap;
use std::io::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::object::StdClass;
use php_value::{Handle, Key, PhpArray, PhpString, Value, php_array};
use psr_log::{Context, ContextValue, LogLevel};
use rstest::{fixture, rstest};
use symfony_event_dispatcher::EventDispatcher;
use symfony_form::form_factory_interface::FormFactoryInterface as _;
use symfony_form::forms::create_form_factory_builder;
use symfony_form::preloaded_extension::PreloadedExtension;
use symfony_http_foundation::request::{Create, Parameters, Request};
use symfony_http_foundation::response::Response;
use symfony_http_foundation::uploaded_file::UploadedFile as HttpUploadedFile;
use symfony_rate_limiter::rate_limiter_factory::RateLimiterFactory;
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage as RateLimiterStorage;
use symfony_security_csrf::csrf_token::CsrfToken;
use symfony_security_csrf::csrf_token_manager_interface::CsrfTokenManagerInterface;
use symfony_security_csrf::exception::Error as CsrfError;
use symfony_ux_upload::controller::UploadController;
use symfony_ux_upload::dependency_injection::service_objects::uploader_locator_of;
use symfony_ux_upload::exception::Error;
use symfony_ux_upload::form::upload_type::{self, UploadType, UploadTypeArguments};
use symfony_ux_upload::policy::UploadPolicySigner;
use symfony_ux_upload::security::{
    AnonymousUploadContextResolver, AnonymousUploads, UploadContext, UploadContextResolverInterface,
};
use symfony_ux_upload::storage::{InMemoryStorage, StorageInterface};
use symfony_ux_upload::test::{TestUploadContextResolver, UploadedFileFactory};
use symfony_ux_upload::token::{ResumeTokenHandler, UploadTokenHandler};
use symfony_ux_upload::upload::{PendingUpload, UploadedFile};
use symfony_ux_upload::uploader::{Uploader, UploaderOptions};
use symfony_ux_upload::uploader_interface::{
    ChunkData, NewUpload, UploaderConfig, UploaderInterface,
};
use symfony_ux_upload::uploader_locator::UploaderLocator;
use symfony_ux_upload::url::{SymfonyUploadUrlGenerator, UploadUrlGeneratorInterface};
use tempfile::TempPath;

use crate::helpers::{
    StubStorage, StubUploader, StubUrlGenerator, TestLogger, contents, hash, json, json_encode,
    locator, request, text, uri_signer,
};

/// `createStub(CsrfTokenManagerInterface::class)`: the value of the only
/// valid token for uploads.
#[derive(Debug)]
struct StubCsrfTokenManager(Option<&'static str>);

impl CsrfTokenManagerInterface for StubCsrfTokenManager {
    fn get_token(&self, _token_id: &str) -> Result<CsrfToken, CsrfError> {
        panic!("no call is expected")
    }

    fn refresh_token(&self, _token_id: &str) -> Result<CsrfToken, CsrfError> {
        panic!("no call is expected")
    }

    fn remove_token(&self, _token_id: &str) -> Result<Option<String>, CsrfError> {
        panic!("no call is expected")
    }

    fn is_token_valid(&self, token: &CsrfToken) -> Result<bool, CsrfError> {
        Ok(token.get_id() == "ux_upload" && Some(token.get_value()) == self.0)
    }
}

/// What `setUp()` makes.
struct Fixture {
    storage: Arc<InMemoryStorage>,
    url_generator: Arc<dyn UploadUrlGeneratorInterface>,
    uploader: Arc<Uploader>,
}

/// `new UriSigner('test-secret-key')`.
fn token_handler(storage: Arc<dyn StorageInterface>) -> UploadTokenHandler {
    UploadTokenHandler::new(uri_signer("test-secret-key"), storage, None, None, None).unwrap()
}

fn policy_signer() -> UploadPolicySigner {
    let ttl = UploadPolicySigner::DEFAULT_TTL;
    UploadPolicySigner::new(uri_signer("test-secret-key"), ttl)
}

fn resume_token_handler() -> ResumeTokenHandler {
    let ttl = ResumeTokenHandler::DEFAULT_TTL;
    ResumeTokenHandler::new(uri_signer("test-secret-key"), ttl)
}

#[fixture]
fn fixture() -> Fixture {
    let router = StubUrlGenerator(|_: &str, parameters: &PhpArray| {
        let upload_id = text(parameters.get(&Key::from("uploadId")));
        format!("http://example.com/upload/{upload_id}")
    });
    let signer = uri_signer("test-secret-key");
    let ttl = SymfonyUploadUrlGenerator::DEFAULT_SIGNATURE_EXPIRY;
    let url_generator = SymfonyUploadUrlGenerator::new(Arc::new(router), signer, ttl).unwrap();
    let url_generator: Arc<dyn UploadUrlGeneratorInterface> = Arc::new(url_generator);
    let storage = Arc::new(InMemoryStorage::new(None).unwrap());
    let uploader = uploader_of(
        Arc::<InMemoryStorage>::clone(&storage),
        &url_generator,
        UploaderOptions::default(),
    );
    Fixture {
        storage,
        url_generator,
        uploader,
    }
}

/// `new Uploader($storage, $urlGenerator, new EventDispatcher(), …)`.
fn uploader_of(
    storage: Arc<dyn StorageInterface>,
    url_generator: &Arc<dyn UploadUrlGeneratorInterface>,
    options: UploaderOptions,
) -> Arc<Uploader> {
    let dispatcher = Arc::new(EventDispatcher::new());
    let uploader = Uploader::new(storage, Arc::clone(url_generator), dispatcher, options);
    Arc::new(uploader.unwrap())
}

impl Fixture {
    fn storage(&self) -> Arc<dyn StorageInterface> {
        Arc::<InMemoryStorage>::clone(&self.storage)
    }

    /// `controller()`.
    fn controller(&self) -> UploadController {
        self.controller_with(self.storage())
    }

    /// `controller(storage: $storage)`.
    fn controller_with(&self, storage: Arc<dyn StorageInterface>) -> UploadController {
        UploadController {
            uploader: Arc::<Uploader>::clone(&self.uploader),
            url_generator: Arc::clone(&self.url_generator),
            token_handler: token_handler(Arc::clone(&storage)),
            storage,
            uploaders: None,
            logger: None,
            csrf_token_manager: None,
            init_rate_limiter: None,
            context_resolver: Arc::new(AnonymousUploadContextResolver),
            policy_signer: None,
            resume_token_handler: None,
            anonymous_uploads: AnonymousUploads::Allowed,
        }
    }

    /// `controller(allowAnonymous: false)`.
    fn controller_without_anonymous_uploads(&self) -> UploadController {
        UploadController {
            anonymous_uploads: AnonymousUploads::Denied,
            ..self.controller()
        }
    }

    /// The controller, and the identity that its services resolve.
    fn controller_for(&self, context: UploadContext) -> UploadController {
        let resolver: Arc<dyn UploadContextResolverInterface> =
            Arc::new(TestUploadContextResolver::new(context));
        let signer = uri_signer("test-secret-key");
        let identity = Some(Arc::clone(&resolver));
        let handler = UploadTokenHandler::new(signer, self.storage(), None, identity, None);
        UploadController {
            token_handler: handler.unwrap(),
            context_resolver: resolver,
            ..self.controller()
        }
    }

    /// A new uploader of the fixture's storage.
    fn uploader(&self, options: UploaderOptions) -> Arc<Uploader> {
        uploader_of(self.storage(), &self.url_generator, options)
    }

    fn metadata(&self, upload_id: &str, key: &str) -> Value {
        let metadata = self.storage.get_metadata(upload_id).unwrap();
        field(&metadata.expect("the session has metadata"), key)
    }

    fn url(&self, upload_id: &str) -> String {
        self.url_generator.generate_upload_url(upload_id).unwrap()
    }

    /// `$this->uploader->initializeUpload('test.txt', 4, 'text/plain')`.
    fn initialize(&self, context: Option<&UploadContext>) -> PendingUpload {
        let upload = NewUpload {
            filename: b"test.txt",
            file_size: 4,
            mime_type: b"text/plain",
            context,
            ..NewUpload::default()
        };
        self.uploader.initialize_upload(upload).unwrap()
    }

    /// A completed upload with the content `data`.
    fn complete(&self, context: Option<&UploadContext>) -> UploadedFile {
        let upload_id = self.initialize(context).upload_id;
        let data = ChunkData::new(b"data");
        self.uploader.store_chunk(&upload_id, 0, data).unwrap();
        self.uploader.complete_upload(&upload_id).unwrap()
    }
}

/// `$array[$key] ?? null`.
fn field(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

/// The `filename`, `fileSize` and `mimeType` of a text file.
fn text_file(filename: &str, file_size: i64) -> PhpArray {
    php_array! { "filename" => filename, "fileSize" => file_size, "mimeType" => "text/plain" }
}

/// `$data + [$key => $value]`.
fn with(mut data: PhpArray, key: &str, value: impl Into<Value>) -> PhpArray {
    data.insert(key, value.into());
    data
}

/// `new Request(content: $content)`.
fn content_request(content: &str) -> Handle<Request> {
    let parameters = Parameters {
        content: content.into(),
        ..Parameters::default()
    };
    Handle::new(Request::new(parameters).unwrap())
}

/// `jsonRequest($body)`.
fn json_request(body: PhpArray) -> Handle<Request> {
    content_request(&json_encode(body))
}

/// `chunkRequest($uploadUrl, $index, $content)`.
fn chunk_request(upload_url: &str, index: i64, content: &str) -> Handle<Request> {
    let create = Create {
        method: Some("PUT".into()),
        server: php_array! { "HTTP_X_CHUNK_INDEX" => index.to_string() },
        content: content.into(),
        ..Create::default()
    };
    Handle::new(Request::create_with(upload_url, create).unwrap())
}

/// `directRequest($content, $parameters)`, and the temporary file, which
/// must live as long as the request.
struct DirectRequest {
    request: Handle<Request>,
    _file: TempPath,
}

fn direct_request(content: &[u8], parameters: PhpArray) -> DirectRequest {
    let mut file = tempfile::Builder::new()
        .prefix("ux-upload-direct-")
        .tempfile()
        .unwrap();
    file.write_all(content).unwrap();
    let file = file.into_temp_path();
    let string = |key: &str, default: &str| match field(&parameters, key) {
        Value::String(value) => value,
        _ => PhpString::from(default),
    };
    let upload = HttpUploadedFile::new(
        file.to_str().unwrap(),
        string("filename", "upload.bin"),
        Some(string("mimeType", "application/octet-stream")),
        None,
        true,
    );
    let request = Request::new(Parameters {
        files: php_array! { "file" => Value::Object(Arc::new(upload.unwrap())) },
        request: parameters,
        ..Parameters::default()
    });
    DirectRequest {
        request: Handle::new(request.unwrap()),
        _file: file,
    }
}

/// `$controller->direct($this->directRequest($content, $parameters))`.
fn direct(controller: &UploadController, content: &[u8], parameters: PhpArray) -> Response {
    let direct = direct_request(content, parameters);
    controller.direct(&direct.request).unwrap()
}

/// `$controller->init($this->jsonRequest($body))`.
fn init(controller: &UploadController, body: PhpArray) -> Response {
    controller.init(&json_request(body)).unwrap()
}

/// `$controller->resume($this->jsonRequest($body))`.
fn resume(controller: &UploadController, body: PhpArray) -> Response {
    controller.resume(&json_request(body)).unwrap()
}

/// `$controller->remove($this->jsonRequest($body))`.
fn remove(controller: &UploadController, body: PhpArray) -> Response {
    controller.remove(&json_request(body)).unwrap()
}

/// `initUpload($controller, $fileSize)`: the ID of the upload and its
/// signed URL.
fn init_upload(controller: &UploadController, file_size: i64) -> (String, String) {
    let response = init(controller, text_file("test.txt", file_size));
    assert_status(200, &response);
    let data = decode(&response);
    (
        text(Some(&field(&data, "uploadId"))),
        text(Some(&field(&data, "uploadUrl"))),
    )
}

/// `decode($response)`.
fn decode(response: &Response) -> PhpArray {
    json(response.get_content().expect("a content").as_bytes())
}

#[track_caller]
fn assert_status(expected: i64, response: &Response) {
    let content = response
        .get_content()
        .map(|content| content.to_string_lossy());
    assert_eq!(expected, response.get_status_code(), "{content:?}");
}

/// `assertStringContainsString($error, $this->decode($response)['error'])`.
#[track_caller]
fn assert_error(status: i64, error: &str, response: &Response) {
    assert_status(status, response);
    let actual = text(Some(&field(&decode(response), "error")));
    assert!(actual.contains(error), "{actual}");
}

/// `new RateLimiterFactory([…], new RateLimiterStorage())`.
fn rate_limiter(id: &str, policy: &str, limit: i64) -> Arc<RateLimiterFactory> {
    let config = php_array! {
        "id" => id,
        "policy" => policy,
        "limit" => limit,
        "interval" => "1 minute",
    };
    let storage = Arc::new(RateLimiterStorage::default());
    Arc::new(RateLimiterFactory::new(&config, storage).unwrap())
}

/// A container of one uploader.
fn uploaders_of(name: &str, uploader: Arc<Uploader>) -> Arc<dyn UploaderLocator> {
    let uploader: Arc<dyn UploaderInterface> = uploader;
    Arc::new(HashMap::from([(name.to_owned(), uploader)]))
}

#[rstest]
fn testDirectUploadReturnsResolvableTokenAndExactBytes(fixture: Fixture) {
    let content = b"one request\0payload";
    let size = i64::try_from(content.len()).unwrap();
    let mut parameters = text_file("direct.txt", size);
    parameters.insert("hash", hash("sha256", content).into());
    parameters.insert("hashAlgorithm", "sha256".into());
    parameters.insert("digest", hash("sha256", content).into());

    let response = direct(&fixture.controller(), content, parameters);
    assert_status(200, &response);
    let payload = decode(&response);

    let upload_id = text(Some(&field(&payload, "uploadId")));
    assert_ne!(upload_id, "");
    let meta = php_array! {
        "filename" => "direct.txt",
        "mimeType" => "text/plain",
        "size" => size,
    };
    assert!(field(&payload, "meta").identical(&meta.into()));

    let token = text(Some(&field(&payload, "token")));
    let completed = token_handler(fixture.storage()).resolve(Some(token.as_bytes()), None);
    let completed = completed.unwrap().unwrap();
    assert_eq!(completed.get_id(), upload_id);
    assert_eq!(contents(&completed.open_stream().unwrap()), content);
}

#[rstest]
fn testDirectUploadEnforcesCsrfPolicyNamedUploaderAndContext(fixture: Fixture) {
    let policy_signer = policy_signer();
    let allowed_types = ["text/plain".to_owned()];
    let policy_token = policy_signer.issue("avatar", 16, &allowed_types, 1, Some("profile.avatar"));
    let named_uploader = fixture.uploader(UploaderOptions {
        name: "avatar".to_owned(),
        ..UploaderOptions::default()
    });
    let context = UploadContext::new(Some("owner-1"), Some("tenant-1"), None);
    let controller = UploadController {
        uploaders: Some(uploaders_of("avatar", named_uploader)),
        csrf_token_manager: Some(Arc::new(StubCsrfTokenManager(Some("valid-token")))),
        policy_signer: Some(policy_signer),
        ..fixture.controller_for(context)
    };
    let mut parameters = text_file("avatar.txt", 4);
    parameters.insert("uploader", "ignored-by-policy".into());
    parameters.insert("policyToken", policy_token.unwrap().into());
    parameters.insert("digest", hash("sha256", b"data").into());

    assert_status(403, &direct(&controller, b"data", parameters.clone()));

    let direct = direct_request(b"data", parameters);
    set_header(&direct.request, "X-CSRF-Token", "valid-token");
    let response = controller.direct(&direct.request).unwrap();
    assert_status(200, &response);

    let token = text(Some(&field(&decode(&response), "token")));
    let context = UploadContext::new(Some("owner-1"), Some("tenant-1"), Some("profile.avatar"));
    let completed = controller
        .token_handler
        .resolve(Some(token.as_bytes()), Some(&context))
        .unwrap()
        .unwrap();
    assert_eq!(completed.get_uploader_name(), "avatar");
    assert_eq!(completed.get_owner_id(), Some("owner-1"));
    assert_eq!(completed.get_tenant_id(), Some("tenant-1"));
    assert_eq!(completed.get_field_name(), Some("profile.avatar"));
}

/// `$request->headers->set($name, $value)`.
fn set_header(request: &Handle<Request>, name: &str, value: &str) {
    let set = |request: &mut Request| request.headers_mut().set(name.as_bytes(), value, true);
    request.with_mut(set).unwrap();
}

#[rstest]
fn testDirectUploadReturns413ForDeclaredOrTransmittedOversize(fixture: Fixture) {
    let controller = UploadController {
        uploader: fixture.uploader(UploaderOptions {
            chunk_size: 4,
            ..UploaderOptions::default()
        }),
        ..fixture.controller()
    };

    assert_status(413, &direct(&controller, b"data", text_file("x", 5)));
    let transmitted = vec![b'x'; 70_000];
    assert_status(413, &direct(&controller, &transmitted, text_file("x", 4)));
}

#[rstest]
fn testDirectUploadIsRateLimitedAndRejectsInvalidInput(fixture: Fixture) {
    let controller = UploadController {
        init_rate_limiter: Some(rate_limiter("ux_upload_direct", "fixed_window", 1)),
        ..fixture.controller()
    };

    let empty = Handle::new(Request::new(Parameters::default()).unwrap());
    assert_status(400, &controller.direct(&empty).unwrap());
    assert_status(429, &direct(&controller, b"data", text_file("x", 4)));
}

#[rstest]
fn testDirectUploadRejectsMalformedMetadataAndPolicyViolations(fixture: Fixture) {
    let policy_signer = policy_signer();
    let allowed_types = ["text/plain".to_owned()];
    let policy = policy_signer.issue("default", 4, &allowed_types, 1, None);
    let policy = policy.unwrap();
    let controller = UploadController {
        policy_signer: Some(policy_signer),
        ..fixture.controller()
    };
    let direct = |content: &[u8], parameters| direct(&controller, content, parameters);

    let malformed = with(text_file("x", 4), "fileSize", "invalid");
    assert_status(400, &direct(b"data", malformed));
    let invalid_policy = with(text_file("x", 4), "policyToken", "invalid");
    assert_status(403, &direct(b"data", invalid_policy));

    let too_large = with(text_file("large.txt", 5), "policyToken", &*policy);
    assert_status(400, &direct(b"12345", too_large));
    let wrong_type = with(text_file("image.png", 4), "mimeType", "image/png");
    let wrong_type = with(wrong_type, "policyToken", policy);
    assert_status(400, &direct(b"data", wrong_type));
}

#[rstest]
fn testDirectUploadRejectsAFieldSentAsAnArray(fixture: Fixture) {
    let parameters = with(text_file("x", 4), "filename", PhpArray::list(["x".into()]));
    let response = direct(&fixture.controller(), b"data", parameters);

    assert_status(400, &response);
    let error = field(&decode(&response), "error");
    assert_eq!(text(Some(&error)), "Malformed request body");
}

/// The string of the log context's key.
fn context_string(context: &Context, key: &str) -> Option<String> {
    context.iter().find_map(|(name, value)| match value {
        ContextValue::String(value) if name == key => Some(value.clone()),
        _ => None,
    })
}

#[rstest]
fn testDirectUploadLogsUnexpectedFailure(fixture: Fixture) {
    let uploader = StubUploader {
        direct_failure: Some("storage unavailable"),
        ..StubUploader::new(UploaderConfig {
            max_size: 1024,
            allowed_types: Vec::new(),
            chunk_size: 1024,
            integrity_algorithm: "sha256".to_owned(),
            compression: false,
        })
    };
    let logger = Arc::new(TestLogger::default());
    let controller = UploadController {
        uploader: Arc::new(uploader),
        logger: Some(Arc::<TestLogger>::clone(&logger)),
        ..fixture.controller()
    };

    let response = direct(&controller, b"data", text_file("file.txt", 4));

    assert_status(500, &response);
    let error = field(&decode(&response), "error");
    assert_eq!(text(Some(&error)), "Internal server error");

    let records = logger.take();
    let [(LogLevel::Error, _, context)] = &records[..] else {
        panic!("not one error: {records:?}");
    };
    let message = context_string(context, "message");
    assert_eq!(message.as_deref(), Some("storage unavailable"));
    let exception = context.iter().find_map(|(name, value)| match value {
        ContextValue::Exception(exception) if name == "exception" => Some(exception),
        _ => None,
    });
    let exception = exception.expect("the exception is in the context");
    let error = exception.downcast_ref::<Error>().expect("an error");
    assert_eq!(error.class(), Some("RuntimeException"));
}

#[rstest]
fn testDirectUploadTokensSubmitTogetherIntoAMultipleField(fixture: Fixture) {
    let policy_signer = policy_signer();
    let allowed_types = ["text/plain".to_owned()];
    let policy_token = policy_signer.issue("default", 1024, &allowed_types, 3, Some("attachments"));
    let policy_token = policy_token.unwrap();
    let token_handler = token_handler(fixture.storage());
    let controller = UploadController {
        token_handler: token_handler.clone(),
        policy_signer: Some(policy_signer.clone()),
        ..fixture.controller()
    };

    let tokens = [0, 1, 2].map(|index| {
        let content = format!("file-{index}");
        let size = i64::try_from(content.len()).unwrap();
        let mut parameters = text_file(&format!("{index}.txt"), size);
        parameters.insert("digest", hash("sha256", content.as_bytes()).into());
        parameters.insert("policyToken", (&*policy_token).into());
        let response = direct(&controller, content.as_bytes(), parameters);
        assert_status(200, &response);
        text(Some(&field(&decode(&response), "token")))
    });
    let context = UploadContext::new(None, None, Some("attachments"));
    for token in &tokens {
        let resolved = token_handler.resolve(Some(token.as_bytes()), Some(&context));
        assert!(resolved.unwrap().is_some());
    }

    let upload_type = UploadType::new(UploadTypeArguments {
        url_generator: Arc::new(StubUrlGenerator(|_: &str, _: &PhpArray| String::new())),
        token_handler,
        uploaders: None,
        translator: None,
        csrf_token_manager: None,
        policy_signer: Some(policy_signer),
        context_resolver: Arc::new(AnonymousUploadContextResolver),
        anonymous_uploads: AnonymousUploads::Denied,
    });
    let extension = PreloadedExtension::new(vec![Arc::new(upload_type)], Vec::new(), None);
    let form = create_form_factory_builder()
        .add_extension(Arc::new(extension))
        .get_form_factory()
        .create_named(
            "attachments",
            upload_type::CLASS,
            Value::Null,
            php_array! { "multiple" => true, "max_files" => 3 },
        )
        .unwrap();
    let submitted = PhpArray::list(
        tokens
            .iter()
            .map(|token| php_array! { "token" => &**token }.into()),
    );
    form.submit(json_encode(submitted).into(), true).unwrap();

    assert!(form.is_synchronized());
    let Value::Array(data) = form.get_data().unwrap() else {
        panic!("the data is no array");
    };
    assert_eq!(data.len(), 3);
}

#[rstest]
fn testInitActionWithValidCsrfToken(fixture: Fixture) {
    let controller = UploadController {
        csrf_token_manager: Some(Arc::new(StubCsrfTokenManager(Some("valid-token")))),
        ..fixture.controller()
    };
    let request = json_request(text_file("test.txt", 1000));
    set_header(&request, "X-CSRF-Token", "valid-token");

    assert_status(200, &controller.init(&request).unwrap());
}

#[rstest]
fn testInitActionWithInvalidCsrfToken(fixture: Fixture) {
    let controller = UploadController {
        csrf_token_manager: Some(Arc::new(StubCsrfTokenManager(None))),
        ..fixture.controller()
    };
    let request = json_request(text_file("test.txt", 1000));
    set_header(&request, "X-CSRF-Token", "invalid-token");

    let response = controller.init(&request).unwrap();
    assert_error(403, "Invalid CSRF token", &response);
}

#[rstest]
fn testMutationWithoutCsrfTokenIsRejectedWhenCsrfIsAvailable(fixture: Fixture) {
    let upload_id = fixture.initialize(None).upload_id;
    let controller = UploadController {
        csrf_token_manager: Some(Arc::new(StubCsrfTokenManager(None))),
        ..fixture.controller()
    };
    let request = chunk_request(&fixture.url(&upload_id), 0, "data");

    let response = controller.handle(&request, &upload_id).unwrap();

    assert_status(403, &response);
    let chunks = fixture.storage.list_chunks(&upload_id).unwrap();
    assert_eq!(chunks, Vec::<i64>::new());
}

#[rstest]
fn testSignedFormPolicyIsEnforcedAndCannotBeTampered(fixture: Fixture) {
    let policy_signer = policy_signer();
    let allowed_types = ["text/plain".to_owned()];
    let policy = policy_signer.issue("default", 10, &allowed_types, 1, None);
    let policy = policy.unwrap();
    let controller = UploadController {
        policy_signer: Some(policy_signer),
        ..fixture.controller()
    };

    let too_large = with(text_file("large.txt", 11), "policyToken", &*policy);
    assert_status(400, &init(&controller, too_large));

    let wrong_mime = with(text_file("image.png", 4), "mimeType", "image/png");
    let wrong_mime = with(wrong_mime, "policyToken", &*policy);
    assert_status(400, &init(&controller, wrong_mime));

    let tampered = format!("{policy}tampered");
    let tampered = with(text_file("small.txt", 4), "policyToken", tampered);
    assert_status(403, &init(&controller, tampered));
}

#[rstest]
fn testResumeTokenCannotCrossSignedFormFields(fixture: Fixture) {
    let policy_signer = policy_signer();
    let allowed_types = ["text/plain".to_owned()];
    let policy_of = |field| {
        let policy = policy_signer.issue("default", 1000, &allowed_types, 1, Some(field));
        policy.unwrap()
    };
    let field_a = policy_of("profile.attachment");
    let field_b = policy_of("profile.avatar");
    let controller = UploadController {
        policy_signer: Some(policy_signer),
        resume_token_handler: Some(resume_token_handler()),
        ..fixture.controller()
    };
    let body = with(text_file("private.txt", 4), "policyToken", &*field_a);
    let payload = decode(&init(&controller, body));

    let upload_id = text(Some(&field(&payload, "uploadId")));
    let stored = fixture.metadata(&upload_id, "field");
    assert_eq!(text(Some(&stored)), "profile.attachment");

    let resume_with = |policy: &str| {
        let body = php_array! {
            "resumeToken" => field(&payload, "resumeToken"),
            "policyToken" => policy,
        };
        resume(&controller, body)
    };
    assert_status(403, &resume_with(&field_b));
    assert_status(200, &resume_with(&field_a));
}

#[rstest]
fn testMalformedJsonBodyIsRejectedWithBadRequest(fixture: Fixture) {
    let controller = fixture.controller();
    let request = || content_request("{invalid json");
    for response in [
        controller.init(&request()),
        controller.resume(&request()),
        controller.remove(&request()),
    ] {
        assert_error(400, "Malformed request body", &response.unwrap());
    }
}

#[rstest]
fn testHandleChunkAcceptsIdenticalRetransmission(fixture: Fixture) {
    let controller = fixture.controller();
    let (upload_id, upload_url) = init_upload(&controller, 1000);

    let request = chunk_request(&upload_url, 0, "data");
    controller.handle(&request, &upload_id).unwrap();
    let response = controller.handle(&request, &upload_id).unwrap();

    assert_status(200, &response);
    assert!(field(&decode(&response), "success").identical(&true.into()));
}

#[rstest]
fn testHandleChunkRejectsOverwriteAndPreservesOriginalChunk(fixture: Fixture) {
    let controller = fixture.controller();
    let (upload_id, upload_url) = init_upload(&controller, 8);
    let handle = |request: &Handle<Request>| controller.handle(request, &upload_id).unwrap();

    assert_status(200, &handle(&chunk_request(&upload_url, 0, "original")));
    let response = handle(&chunk_request(&upload_url, 0, "tampered"));
    assert_error(400, "already been uploaded", &response);

    let response = handle(&request(&upload_url, "POST"));
    assert_status(200, &response);
    let token = text(Some(&field(&decode(&response), "token")));
    let completed = token_handler(fixture.storage()).resolve(Some(token.as_bytes()), None);
    let stream = completed.unwrap().unwrap().open_stream().unwrap();
    assert_eq!(contents(&stream), b"original");
}

#[rstest]
fn testHandleReturns404WhenSessionDisappearsDuringUploaderResolution(fixture: Fixture) {
    let calls = AtomicUsize::new(0);
    let storage = Arc::new(StubStorage {
        metadata: Some(Box::new(move |_| {
            Ok((calls.fetch_add(1, Ordering::Relaxed) == 0).then(anonymous_session))
        })),
        ..StubStorage::default()
    });
    let shared: Arc<dyn StorageInterface> = Arc::<StubStorage>::clone(&storage);
    let controller = fixture.controller_with(shared);
    let request = request(&fixture.url("vanished"), "GET");

    assert_status(404, &controller.handle(&request, "vanished").unwrap());
    assert_eq!(storage.calls(), ["getMetadata(vanished)"; 2]);
}

/// The metadata of an upload without an identity.
fn anonymous_session() -> PhpArray {
    php_array! {
        "uploader" => "default",
        "ownerId" => Value::Null,
        "tenantId" => Value::Null,
        "field" => Value::Null,
    }
}

#[rstest]
fn testInvalidNamedUploaderServiceReturnsInternalServerError(fixture: Fixture) {
    let service = Value::Object(Arc::new(StdClass::default()));
    let controller = UploadController {
        uploaders: Some(uploader_locator_of(&locator([("documents", service)]))),
        ..fixture.controller()
    };
    let body = with(text_file("test.txt", 4), "uploader", "documents");

    assert_status(500, &init(&controller, body));
}

#[rstest]
fn testSignedUrlCannotBeUsedByAnotherUploadContext(fixture: Fixture) {
    let controller_of = |tenant| {
        let context = UploadContext::new(Some("owner-a"), Some(tenant), Some("attachment"));
        UploadController {
            token_handler: token_handler(fixture.storage()),
            ..fixture.controller_for(context)
        }
    };
    let (upload_id, upload_url) = init_upload(&controller_of("tenant-a"), 4);

    let metadata = |key| text(Some(&fixture.metadata(&upload_id, key)));
    assert_eq!(metadata("ownerId"), "owner-a");
    assert_eq!(metadata("tenantId"), "tenant-a");
    assert_eq!(metadata("field"), "attachment");

    let response = controller_of("tenant-b").handle(&request(&upload_url, "GET"), &upload_id);
    assert_status(403, &response.unwrap());
}

#[rstest]
fn testRemoveDeletesACompletedTemporaryUpload(fixture: Fixture) {
    let context = UploadContext::new(Some("owner-a"), Some("tenant-a"), Some("attachment"));
    let controller = fixture.controller_for(context.clone());
    let completed = fixture.complete(Some(&context));

    let token = controller.token_handler.generate(&completed, None).unwrap();
    let response = remove(&controller, php_array! { "token" => token });

    assert_status(200, &response);
    let storage = &fixture.storage;
    assert!(!storage.exists(completed.get_storage_path()).unwrap());
    assert!(storage.get_metadata(completed.get_id()).unwrap().is_none());
}

/// A controller whose storage throws, and the logger that must get one
/// error.
fn failing_controller(
    fixture: &Fixture,
    storage: Arc<StubStorage>,
) -> (UploadController, Arc<TestLogger>) {
    let logger = Arc::new(TestLogger::default());
    let shared: Arc<dyn StorageInterface> = storage;
    let options = UploaderOptions::default();
    let controller = UploadController {
        uploader: uploader_of(Arc::clone(&shared), &fixture.url_generator, options),
        logger: Some(Arc::<TestLogger>::clone(&logger)),
        ..fixture.controller_with(shared)
    };
    (controller, logger)
}

#[rstest]
fn testHandleWithLogger(fixture: Fixture) {
    let storage = StubStorage::failing("getMetadata", "Unexpected error");
    let (controller, logger) = failing_controller(&fixture, storage);
    let request = request(&fixture.url("unknown"), "GET");

    assert_status(500, &controller.handle(&request, "unknown").unwrap());
    assert_eq!(logger.levels(), [LogLevel::Error]);
}

#[rstest]
fn testInitInternalErrorWithLogger(fixture: Fixture) {
    let storage = StubStorage::failing("initiate", "disk full");
    let (controller, logger) = failing_controller(&fixture, storage);

    assert_status(500, &init(&controller, text_file("test.txt", 100)));
    assert_eq!(logger.levels(), [LogLevel::Error]);
}

#[rstest]
fn testInitAction(fixture: Fixture) {
    let response = init(&fixture.controller(), text_file("test.txt", 1000));

    // `assertInstanceOf(JsonResponse::class, …)`.
    let content_type = response.headers().get("Content-Type", None);
    assert_eq!(content_type.unwrap(), "application/json");
    assert_status(200, &response);
    let data = decode(&response);
    assert!(data.contains_key(&Key::from("uploadId")));
    assert!(data.contains_key(&Key::from("uploadUrl")));
}

#[rstest]
fn testHandleCompleteCanBeRetriedAfterThePendingSessionWasRemoved(fixture: Fixture) {
    let controller = fixture.controller();
    let content = b"test content";
    let size = i64::try_from(content.len()).unwrap();
    let (upload_id, upload_url) = init_upload(&controller, size);
    let chunk = ChunkData::new(content);
    fixture.uploader.store_chunk(&upload_id, 0, chunk).unwrap();

    let complete = request(&upload_url, "POST");
    let first = controller.handle(&complete, &upload_id).unwrap();
    let second = controller.handle(&complete, &upload_id).unwrap();

    assert_status(200, &first);
    assert_status(200, &second);
    let data = decode(&first);
    assert!(field(&data, "success").identical(&true.into()));
    let Value::Array(meta) = field(&data, "meta") else {
        panic!("no meta data");
    };
    let has = |key| meta.contains_key(&Key::from(key));
    assert!(!has("path"));
    assert!(has("filename") && has("mimeType") && has("size"));
    assert!(Value::from(data).identical(&decode(&second).into()));
}

#[rstest]
fn testHandleStatus(fixture: Fixture) {
    let controller = fixture.controller();
    let (upload_id, upload_url) = init_upload(&controller, 1000);

    let response = controller.handle(&request(&upload_url, "GET"), &upload_id);
    let response = response.unwrap();
    assert_status(200, &response);
    assert!(decode(&response).contains_key(&Key::from("progress")));
}

#[rstest]
fn testHandleCancel(fixture: Fixture) {
    let controller = fixture.controller();
    let (upload_id, upload_url) = init_upload(&controller, 1000);

    let response = controller.handle(&request(&upload_url, "DELETE"), &upload_id);
    let response = response.unwrap();
    assert_status(200, &response);
    assert!(field(&decode(&response), "success").identical(&true.into()));
}

#[rstest]
fn testHandleTamperedSignature(fixture: Fixture) {
    let controller = fixture.controller();
    let (upload_id, upload_url) = init_upload(&controller, 1000);
    let (start, signature) = upload_url.split_once("_hash=").unwrap();
    let end = signature.find('&').map_or("", |end| &signature[end..]);
    let tampered_url = format!("{start}_hash=tampered{end}");

    let response = controller.handle(&request(&tampered_url, "GET"), &upload_id);
    assert_error(403, "Invalid or expired", &response.unwrap());
}

#[rstest]
fn testHandleMissingChunkIndexHeader(fixture: Fixture) {
    let controller = fixture.controller();
    let (upload_id, upload_url) = init_upload(&controller, 1000);
    let create = Create {
        method: Some("PUT".into()),
        content: "chunk data".into(),
        ..Create::default()
    };
    let request = Request::create_with(&upload_url, create).unwrap();

    let response = controller.handle(&Handle::new(request), &upload_id);
    assert_error(400, "X-Chunk-Index", &response.unwrap());
}

#[rstest]
#[case::missing_filename(
    php_array! { "fileSize" => 1000, "mimeType" => "text/plain" },
    "filename"
)]
#[case::missing_file_size(
    php_array! { "filename" => "test.txt", "mimeType" => "text/plain" },
    "fileSize"
)]
fn testInitRejectsAnIncompletePayload(
    fixture: Fixture,
    #[case] payload: PhpArray,
    #[case] missing_field: &str,
) {
    assert_error(400, missing_field, &init(&fixture.controller(), payload));
}

#[rstest]
#[case::filename_as_a_list(
    php_array! { "filename" => PhpArray::list(["a.txt".into()]), "fileSize" => 1000 },
    "filename"
)]
#[case::file_size_as_text(
    php_array! { "filename" => "a.txt", "fileSize" => "large" },
    "fileSize"
)]
#[case::mime_type_as_a_number(
    php_array! { "filename" => "a.txt", "fileSize" => 1000, "mimeType" => 42 },
    "mimeType"
)]
#[case::uploader_as_a_list(
    php_array! {
        "filename" => "a.txt",
        "fileSize" => 1000,
        "uploader" => PhpArray::list(["avatar".into()]),
    },
    "uploader"
)]
fn testInitRejectsAMalformedPayload(
    fixture: Fixture,
    #[case] payload: PhpArray,
    #[case] field: &str,
) {
    assert_error(400, field, &init(&fixture.controller(), payload));
}

#[rstest]
fn testMethodNotAllowed(fixture: Fixture) {
    let controller = fixture.controller();
    let (upload_id, upload_url) = init_upload(&controller, 1000);

    let response = controller.handle(&request(&upload_url, "PATCH"), &upload_id);
    assert_status(405, &response.unwrap());
}

#[rstest]
fn testInitWithNamedUploader(fixture: Fixture) {
    let named_uploader = fixture.uploader(UploaderOptions {
        name: "avatar".to_owned(),
        ..UploaderOptions::default()
    });
    let controller = UploadController {
        uploaders: Some(uploaders_of("avatar", named_uploader)),
        ..fixture.controller()
    };
    let response = init(
        &controller,
        php_array! {
            "filename" => "avatar.png",
            "fileSize" => 500,
            "mimeType" => "image/png",
            "uploader" => "avatar",
        },
    );

    assert_status(200, &response);
    assert!(decode(&response).contains_key(&Key::from("uploadId")));
}

#[rstest]
fn testInitUsesTheUploaderNamedDefaultOfTheLocator(fixture: Fixture) {
    let default = fixture.uploader(UploaderOptions {
        max_size: 100,
        ..UploaderOptions::default()
    });
    let controller = UploadController {
        uploaders: Some(uploaders_of("default", default)),
        ..fixture.controller()
    };

    let payload = text_file("test.txt", 500);
    for body in [with(payload.clone(), "uploader", "default"), payload] {
        assert_error(400, "100 bytes", &init(&controller, body));
    }
}

#[rstest]
fn testInitWithUnknownUploaderReturns400(fixture: Fixture) {
    let body = with(text_file("test.txt", 1000), "uploader", "nonexistent");
    assert_error(400, "Unknown uploader", &init(&fixture.controller(), body));
}

#[rstest]
fn testInitDefaultMimeType(fixture: Fixture) {
    let body = php_array! { "filename" => "test.bin", "fileSize" => 100 };
    let response = init(&fixture.controller(), body);

    assert_status(200, &response);
    let upload_id = text(Some(&field(&decode(&response), "uploadId")));
    let mime_type = fixture.metadata(&upload_id, "mimeType");
    assert_eq!(text(Some(&mime_type)), "application/octet-stream");
}

#[rstest]
fn testHandleStatusReturns404WhenSessionMissing(fixture: Fixture) {
    let controller = fixture.controller();
    let (upload_id, upload_url) = init_upload(&controller, 1000);
    fixture.uploader.cancel_upload(&upload_id).unwrap();

    let response = controller.handle(&request(&upload_url, "GET"), &upload_id);
    assert_status(404, &response.unwrap());
}

#[rstest]
fn testInitRateLimitRejectsWhenExceeded(fixture: Fixture) {
    let controller = UploadController {
        init_rate_limiter: Some(rate_limiter("ux_upload_init", "sliding_window", 2)),
        ..fixture.controller()
    };
    let init = || init(&controller, text_file("test.txt", 1000));

    assert_status(200, &init());
    assert_status(200, &init());
    assert_error(429, "Too many requests", &init());
}

#[rstest]
fn testResumeRejectsMissingCsrfHandlerAndInvalidPolicy(fixture: Fixture) {
    let with_csrf = UploadController {
        csrf_token_manager: Some(Arc::new(StubCsrfTokenManager(None))),
        resume_token_handler: Some(resume_token_handler()),
        ..fixture.controller()
    };
    assert_status(403, &with_csrf.resume(&content_request("{}")).unwrap());

    let request = content_request(r#"{"resumeToken":"token"}"#);
    assert_status(403, &fixture.controller().resume(&request).unwrap());

    let with_policy = UploadController {
        policy_signer: Some(policy_signer()),
        resume_token_handler: Some(resume_token_handler()),
        ..fixture.controller()
    };
    let body = php_array! { "resumeToken" => "invalid", "policyToken" => "invalid" };
    assert_status(403, &resume(&with_policy, body));
}

/// `['resumeToken' => $handler->generate($uploadId, $context)]`.
fn resume_body(upload_id: &str, context: &UploadContext) -> PhpArray {
    let token = resume_token_handler().generate(upload_id, context);
    php_array! { "resumeToken" => token.unwrap() }
}

#[rstest]
fn testResumeRejectsMissingSessionAndMismatchedContext(fixture: Fixture) {
    let controller = UploadController {
        resume_token_handler: Some(resume_token_handler()),
        ..fixture.controller()
    };
    let missing = resume_body("missing", &UploadContext::default());
    assert_status(404, &resume(&controller, missing));

    let metadata = with(anonymous_session(), "ownerId", "owner-a");
    fixture.storage.initiate("owned", &metadata).unwrap();
    let owner_b = UploadContext::new(Some("owner-b"), None, None);
    let owned_controller = UploadController {
        resume_token_handler: Some(resume_token_handler()),
        ..fixture.controller_for(owner_b.clone())
    };
    assert_status(
        403,
        &resume(&owned_controller, resume_body("owned", &owner_b)),
    );
}

#[rstest]
fn testResumeMapsDomainAndUnexpectedFailures(fixture: Fixture) {
    let resumable = |controller| UploadController {
        resume_token_handler: Some(resume_token_handler()),
        ..controller
    };
    let context = UploadContext::default();

    let missing_storage = StubStorage {
        metadata: Some(Box::new(|_| {
            Err(Error::UploadSessionNotFound("upload-1".to_owned()))
        })),
        ..StubStorage::default()
    };
    let missing = resumable(fixture.controller_with(Arc::new(missing_storage)));
    assert_status(404, &resume(&missing, resume_body("upload-1", &context)));

    let metadata = with(anonymous_session(), "uploader", "missing");
    let upload_id = "unknown-uploader";
    fixture.storage.initiate(upload_id, &metadata).unwrap();
    let invalid = resumable(fixture.controller());
    assert_status(400, &resume(&invalid, resume_body(upload_id, &context)));

    let broken_storage = StubStorage::failing("getMetadata", "backend down");
    let (broken, logger) = failing_controller(&fixture, broken_storage);
    let broken = resumable(broken);
    assert_status(500, &resume(&broken, resume_body("upload-1", &context)));
    assert_eq!(logger.levels(), [LogLevel::Error]);
}

#[rstest]
fn testRemoveRejectsCsrfPolicyAndTokenFailures(fixture: Fixture) {
    let with_csrf = UploadController {
        csrf_token_manager: Some(Arc::new(StubCsrfTokenManager(None))),
        ..fixture.controller()
    };
    assert_status(403, &with_csrf.remove(&content_request("{}")).unwrap());

    let controller = UploadController {
        policy_signer: Some(policy_signer()),
        ..fixture.controller()
    };
    let invalid = |key| remove(&controller, php_array! { key => "invalid" });
    assert_status(403, &invalid("policyToken"));
    assert_status(404, &invalid("token"));
}

#[rstest]
fn testRemoveLogsStorageFailure(fixture: Fixture) {
    let storage = StubStorage::failing("delete", "delete failed");
    let (controller, logger) = failing_controller(&fixture, storage);
    let storage = Arc::clone(&controller.storage);
    let content = UploadedFileFactory::DEFAULT_CONTENT;
    let upload = UploadedFileFactory::default().create(Some(storage), content);

    let token = controller.token_handler.generate(&upload.unwrap(), None);
    let response = remove(&controller, php_array! { "token" => token.unwrap() });

    assert_status(500, &response);
    assert_eq!(logger.levels(), [LogLevel::Error]);
}

#[rstest]
fn testChunkRejectsDeclaredAndActualOversizeBeforeStorage(fixture: Fixture) {
    // The stub panics in `storeChunk()`.
    let uploader = StubUploader::new(UploaderConfig {
        max_size: 100,
        allowed_types: Vec::new(),
        chunk_size: 4,
        integrity_algorithm: "sha256".to_owned(),
        compression: false,
    });
    let upload_id = "small-chunks";
    fixture
        .storage
        .initiate(upload_id, &anonymous_session())
        .unwrap();
    let controller = UploadController {
        uploader: Arc::new(uploader),
        ..fixture.controller()
    };
    let url = fixture.url(upload_id);

    let declared = chunk_request(&url, 0, "data");
    set_header(&declared, "Content-Length", "9");
    assert_status(400, &controller.handle(&declared, upload_id).unwrap());

    let actual = chunk_request(&url, 0, "12345");
    actual.with_mut(|request| request.headers_mut().remove("Content-Length"));
    assert_status(400, &controller.handle(&actual, upload_id).unwrap());
}

#[rstest]
fn testAnonymousInitializationIsRejectedByDefault(fixture: Fixture) {
    let controller = UploadController {
        anonymous_uploads: AnonymousUploads::default(),
        ..fixture.controller()
    };
    let response = init(&controller, text_file("test.txt", 1000));
    assert_error(403, "Anonymous uploads are disabled", &response);
}

#[rstest]
fn testAnonymousInitializationIsAcceptedWhenExplicitlyAllowed(fixture: Fixture) {
    let controller = fixture.controller();
    assert_status(200, &init(&controller, text_file("test.txt", 1000)));
}

#[rstest]
fn testAnonymousDirectUploadIsRejectedWhenAnonymousUploadsAreDisabled(fixture: Fixture) {
    let denied = fixture.controller_without_anonymous_uploads();
    let response = direct(&denied, b"data", text_file("test.txt", 4));
    assert_error(403, "Anonymous uploads are disabled", &response);
    let context = UploadContext::default();
    let pending = fixture.storage.count_pending_by_context(&context);
    assert_eq!(pending.unwrap(), 0);

    let allowed = fixture.controller();
    assert_status(200, &direct(&allowed, b"data", text_file("test.txt", 4)));
}

#[rstest]
fn testAnonymousResumeIsRejectedWhenAnonymousUploadsAreDisabled(fixture: Fixture) {
    let upload_id = fixture.initialize(None).upload_id;
    let request = json_request(resume_body(&upload_id, &UploadContext::default()));
    let resume = |controller| {
        let controller = UploadController {
            resume_token_handler: Some(resume_token_handler()),
            ..controller
        };
        controller.resume(&request).unwrap()
    };

    let response = resume(fixture.controller_without_anonymous_uploads());
    assert_error(403, "Anonymous uploads are disabled", &response);
    assert_status(200, &resume(fixture.controller()));
}

#[rstest]
fn testAnonymousRemoveIsRejectedWhenAnonymousUploadsAreDisabled(fixture: Fixture) {
    let completed = fixture.complete(None);
    let token = token_handler(fixture.storage()).generate(&completed, None);
    let request = json_request(php_array! { "token" => token.unwrap() });
    let exists = || {
        fixture
            .storage
            .exists(completed.get_storage_path())
            .unwrap()
    };

    let denied = fixture.controller_without_anonymous_uploads();
    let response = denied.remove(&request).unwrap();
    assert_error(403, "Anonymous uploads are disabled", &response);
    assert!(exists());

    assert_status(200, &fixture.controller().remove(&request).unwrap());
    assert!(!exists());
}

#[rstest]
fn testAnIdentifiedOwnerNeedsNoAnonymousOptIn(fixture: Fixture) {
    let context = UploadContext::new(Some("owner-1"), None, None);
    let controller = UploadController {
        anonymous_uploads: AnonymousUploads::Denied,
        ..fixture.controller_for(context)
    };
    assert_status(200, &init(&controller, text_file("test.txt", 1000)));
}
