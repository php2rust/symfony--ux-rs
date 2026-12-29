//! Port of `UploadController`: the endpoints that the JavaScript controller
//! calls.
//!
//! Upstream: symfony/ux-upload src/Controller/UploadController.php

use std::fmt;
use std::result::Result as StdResult;
use std::sync::Arc;

use php_value::filter::{FILTER_VALIDATE_INT, filter_var};
use php_value::numeric::is_numeric;
use php_value::ops::to_int;
use php_value::{Handle, PhpArray, PhpString, Value, php_array};
use psr_log::{Context, ContextValue, LoggerInterface};
use symfony_http_foundation::file_bag::uploaded_file;
use symfony_http_foundation::input_bag::InputBag;
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::response::Response;
use symfony_http_foundation::uploaded_file::UploadedFile as HttpUploadedFile;
use symfony_rate_limiter::rate_limiter_factory_interface::RateLimiterFactoryInterface;
use symfony_security_csrf::csrf_token::CsrfToken;
use symfony_security_csrf::csrf_token_manager_interface::CsrfTokenManagerInterface;

use crate::exception::{Error, Result};
use crate::php::{get, get_int, get_string, get_text};
use crate::policy::{UploadPolicy, UploadPolicySigner};
use crate::security::{AnonymousUploads, UploadContext, UploadContextResolverInterface};
use crate::storage::StorageInterface;
use crate::token::{ResumeTokenHandler, UploadTokenHandler};
use crate::upload::{PendingUpload, UploadedFile};
use crate::uploader_interface::{ChunkData, NewUpload, UploaderInterface};
use crate::uploader_locator::UploaderLocator;
use crate::url::UploadUrlGeneratorInterface;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Upload\\Controller\\UploadController";

const REQUEST_EXCEPTION: &str =
    "Symfony\\Component\\HttpFoundation\\Exception\\RequestExceptionInterface";

/// The arguments of `new UploadController(…)`.
#[derive(Clone)]
pub struct UploadController {
    /// `$uploader`: the default uploader.
    pub uploader: Arc<dyn UploaderInterface>,
    /// `$urlGenerator`.
    pub url_generator: Arc<dyn UploadUrlGeneratorInterface>,
    /// `$tokenHandler`.
    pub token_handler: UploadTokenHandler,
    /// `$storage`.
    pub storage: Arc<dyn StorageInterface>,
    /// `$uploaders`.
    pub uploaders: Option<Arc<dyn UploaderLocator>>,
    /// `$logger`.
    pub logger: Option<Arc<dyn LoggerInterface>>,
    /// `$csrfTokenManager`.
    pub csrf_token_manager: Option<Arc<dyn CsrfTokenManagerInterface>>,
    /// `$initRateLimiter`.
    pub init_rate_limiter: Option<Arc<dyn RateLimiterFactoryInterface>>,
    /// `$contextResolver`.
    pub context_resolver: Arc<dyn UploadContextResolverInterface>,
    /// `$policySigner`.
    pub policy_signer: Option<UploadPolicySigner>,
    /// `$resumeTokenHandler`.
    pub resume_token_handler: Option<ResumeTokenHandler>,
    /// `$allowAnonymous`.
    pub anonymous_uploads: AnonymousUploads,
}

/// The errors that an endpoint answers without a log entry.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Expected {
    /// `UploadSessionNotFoundException`: 404.
    MissingSession,
    /// `InvalidArgumentException` and `ValidationException`: 400 with the
    /// message.
    InvalidUpload,
    /// `RequestExceptionInterface`: 400.
    MalformedRequest,
}

/// What an endpoint does with the errors of its work.
struct Endpoint {
    /// The log message for an error that is not expected.
    failure: &'static str,
    expected: &'static [Expected],
}

const INIT: Endpoint = Endpoint {
    failure: "Upload init failed: {message}",
    expected: &[Expected::InvalidUpload, Expected::MalformedRequest],
};
const DIRECT: Endpoint = Endpoint {
    failure: "Direct upload failed: {message}",
    expected: &[Expected::InvalidUpload, Expected::MalformedRequest],
};
const RESUME: Endpoint = Endpoint {
    failure: "Upload resume failed: {message}",
    expected: &[
        Expected::MissingSession,
        Expected::InvalidUpload,
        Expected::MalformedRequest,
    ],
};
const HANDLE: Endpoint = Endpoint {
    failure: "Upload operation failed: {message}",
    expected: &[Expected::MissingSession, Expected::InvalidUpload],
};
const REMOVE: Endpoint = Endpoint {
    failure: "Completed upload removal failed: {message}",
    expected: &[Expected::MalformedRequest],
};

/// A policy token that is not valid.
struct InvalidPolicy;

#[expect(
    clippy::missing_errors_doc,
    reason = "the endpoints answer the errors; only the work before and after the upload can fail"
)]
impl UploadController {
    // The request is locked only while a value is read from it: the
    // services can read the current request too.

    /// `init($request)`: starts a session.
    pub fn init(&self, request: &Handle<Request>) -> Result<Response> {
        // Before the body is read, so that a flood of requests costs little.
        if self.is_initialization_rate_limited(request)? {
            return error("Too many requests", 429);
        }
        let result = self.try_init(request);
        self.answer(&INIT, result, Vec::new)
    }

    fn try_init(&self, request: &Handle<Request>) -> Result<Response> {
        let payload = request.with_mut(Request::to_array)?;
        if !self.is_csrf_valid(request)? {
            return invalid_csrf_token();
        }
        if let Some(denied) = self.deny_anonymous_upload()? {
            return Ok(denied);
        }
        let required = |key: &str| {
            get(&payload, key).ok_or_else(|| {
                Error::InvalidArgument(format!("Missing \"{key}\" field in request body."))
            })
        };
        let filename = required("filename")?;
        let file_size = required("fileSize")?;
        let filename = string_field("filename", filename)?;
        let file_size = match file_size {
            Value::Int(size) => *size,
            Value::String(size)
                if !size.is_empty() && size.as_bytes().iter().all(u8::is_ascii_digit) =>
            {
                to_int(file_size)
            }
            _ => {
                return Err(Error::InvalidArgument(
                    "The \"fileSize\" field must be an integer.".to_owned(),
                ));
            }
        };
        let default_type = PhpString::from("application/octet-stream");
        let mime_type = get(&payload, "mimeType")
            .map_or(Ok(&default_type), |value| string_field("mimeType", value))?;
        let requested = get(&payload, "uploader")
            .map(|value| string_field("uploader", value))
            .transpose()?
            .map(|name| name.to_string_lossy().into_owned());
        let Ok(policy) = self.payload_policy(&payload)? else {
            return invalid_policy();
        };
        let uploader = self.requested_uploader(policy.as_ref(), requested.as_deref())?;
        if let Some(policy) = &policy {
            policy.check(file_size, mime_type)?;
        }
        let context = self.get_upload_context(policy.as_ref())?;
        let pending = uploader.initialize_upload(NewUpload {
            filename: filename.as_bytes(),
            file_size,
            mime_type: mime_type.as_bytes(),
            hash: get_text(&payload, "hash").as_deref(),
            hash_algorithm: get_text(&payload, "hashAlgorithm").as_deref(),
            context: Some(&context),
            policy: policy.as_ref(),
        })?;
        let upload_url = self.url_generator.generate_upload_url(&pending.upload_id)?;
        let resume_token = self
            .resume_token_handler
            .as_ref()
            .map(|handler| handler.generate(&pending.upload_id, &context))
            .transpose()?;
        json(php_array! {
            "uploadId" => pending.upload_id.as_str(),
            "uploadUrl" => upload_url,
            "config" => session_config(&pending),
            "resumeToken" => resume_token.map_or(Value::Null, Value::from),
        })
    }

    /// `direct($request)`: a session with one chunk, in one request.
    pub fn direct(&self, request: &Handle<Request>) -> Result<Response> {
        if self.is_initialization_rate_limited(request)? {
            return error("Too many requests", 429);
        }
        let result = self.try_direct(request);
        self.answer(&DIRECT, result, Vec::new)
    }

    fn try_direct(&self, request: &Handle<Request>) -> Result<Response> {
        if !self.is_csrf_valid(request)? {
            return invalid_csrf_token();
        }
        if let Some(denied) = self.deny_anonymous_upload()? {
            return Ok(denied);
        }
        let (file, fields) = request.with(|request| {
            let file = request.files().get("file", Value::Null);
            (file, request.request().clone())
        });
        let file = uploaded_file(&file)
            .filter(|file| file.is_valid())
            .ok_or_else(|| {
                Error::InvalidArgument("Missing or invalid \"file\" upload.".to_owned())
            })?;
        let filename = fields.get_string("filename", file.get_client_original_name().clone())?;
        let file_size = filter_var(
            &fields.get("fileSize", Value::Null)?,
            FILTER_VALIDATE_INT,
            &Value::Int(0),
        );
        let Ok(Value::Int(file_size)) = file_size else {
            return Err(Error::InvalidArgument(
                "Missing or invalid \"fileSize\" field.".to_owned(),
            ));
        };
        let mime_type = fields.get_string("mimeType", "application/octet-stream")?;
        let hash = nullable_string(&fields, "hash")?;
        let hash_algorithm = nullable_string(&fields, "hashAlgorithm")?;
        let digest = nullable_string(&fields, "digest")?;
        let policy_token = nullable_string(&fields, "policyToken")?;
        let Ok(policy) = self.policy(policy_token.as_deref())? else {
            return invalid_policy();
        };
        let requested = nullable_string(&fields, "uploader")?;
        let uploader = self.requested_uploader(policy.as_ref(), requested.as_deref())?;
        if let Some(policy) = &policy {
            policy.check(file_size, &mime_type)?;
        }
        let chunk_size = uploader.get_config().chunk_size;
        if let Some(message) = direct_size_error(file, file_size, chunk_size) {
            return error(&message, 413);
        }
        let context = self.get_upload_context(policy.as_ref())?;
        let content_encoding = nullable_string(&fields, "contentEncoding")?;
        let result = uploader.upload_direct(
            NewUpload {
                filename: filename.as_bytes(),
                file_size,
                mime_type: mime_type.as_bytes(),
                hash: hash.as_deref(),
                hash_algorithm: hash_algorithm.as_deref(),
                context: Some(&context),
                policy: policy.as_ref(),
            },
            ChunkData {
                data: &file.file().get_content()?,
                digest: digest.as_deref(),
                compressed: content_encoding.as_deref() == Some("gzip"),
            },
        )?;
        self.completed_response(&result, &context)
    }

    /// `resume($request)`: a new signed URL for a session.
    pub fn resume(&self, request: &Handle<Request>) -> Result<Response> {
        let result = self.try_resume(request);
        self.answer(&RESUME, result, Vec::new)
    }

    fn try_resume(&self, request: &Handle<Request>) -> Result<Response> {
        if !self.is_csrf_valid(request)? {
            return invalid_csrf_token();
        }
        if let Some(denied) = self.deny_anonymous_upload()? {
            return Ok(denied);
        }
        let payload = request.with_mut(Request::to_array)?;
        let (Some(token), Some(handler)) = (
            get_string(&payload, "resumeToken"),
            &self.resume_token_handler,
        ) else {
            return error("Invalid resume token", 403);
        };
        let Ok(policy) = self.payload_policy(&payload)? else {
            return invalid_policy();
        };
        let context = self.get_upload_context(policy.as_ref())?;
        let Some(upload_id) = handler.resolve(token.as_bytes(), &context)? else {
            return error("Invalid or expired resume token", 403);
        };
        let Some(metadata) = self.storage.get_metadata(&upload_id)? else {
            return error("Upload session not found", 404);
        };
        if !belongs_to(&metadata, &context) {
            return wrong_context();
        }
        let uploader = self.resolve_uploader_for_upload(&upload_id)?;
        let pending = PendingUpload {
            filename: get_string(&metadata, "filename")
                .cloned()
                .unwrap_or_default(),
            file_size: get_int(&metadata, "fileSize").unwrap_or_default(),
            mime_type: get_string(&metadata, "mimeType")
                .cloned()
                .unwrap_or_else(|| PhpString::from("application/octet-stream")),
            total_chunks: get_int(&metadata, "totalChunks").unwrap_or_default(),
            chunk_size: uploader.get_config().chunk_size,
            compression: get(&metadata, "compression").is_some_and(Value::is_truthy),
            parallel: get_int(&metadata, "parallel").unwrap_or(1),
            upload_id,
        };
        json(php_array! {
            "uploadId" => pending.upload_id.as_str(),
            "uploadUrl" => self.url_generator.generate_upload_url(&pending.upload_id)?,
            "resumeToken" => token.clone(),
            "config" => session_config(&pending),
        })
    }

    /// `handle($request, $uploadId)`: the signed URL of a session: its
    /// status, a chunk, its completion and its end.
    pub fn handle(&self, request: &Handle<Request>, upload_id: &str) -> Result<Response> {
        if !request.with_mut(|request| self.url_generator.verify_request(request))? {
            return error("Invalid or expired signature", 403);
        }
        let method = request.with_mut(Request::get_method)?;
        if method.as_bytes() != b"GET" && !self.is_csrf_valid(request)? {
            return invalid_csrf_token();
        }
        let result = self.try_handle(request, &method, upload_id);
        self.answer(&HANDLE, result, || {
            vec![
                ("uploadId".to_owned(), upload_id.into()),
                (
                    "method".to_owned(),
                    ContextValue::Value(Value::String(method)),
                ),
            ]
        })
    }

    fn try_handle(
        &self,
        request: &Handle<Request>,
        method: &PhpString,
        upload_id: &str,
    ) -> Result<Response> {
        let metadata = self
            .storage
            .get_metadata(upload_id)?
            .ok_or_else(|| Error::UploadSessionNotFound(upload_id.to_owned()))?;
        let context = UploadContext {
            field_name: get_text(&metadata, "field"),
            ..self.context_resolver.resolve()?
        };
        if !belongs_to(&metadata, &context) {
            return wrong_context();
        }
        let uploader = self.resolve_uploader_for_upload(upload_id)?;
        match method.as_bytes() {
            b"GET" => status(&*uploader, upload_id),
            b"PUT" => chunk(request, &*uploader, upload_id),
            b"POST" => {
                let result = uploader.complete_upload(upload_id)?;
                self.completed_response(&result, &context)
            }
            b"DELETE" => {
                uploader.cancel_upload(upload_id)?;
                success()
            }
            _ => error("Method not allowed", 405),
        }
    }

    /// `remove($request)`: deletes a completed upload that no form used.
    pub fn remove(&self, request: &Handle<Request>) -> Result<Response> {
        let result = self.try_remove(request);
        self.answer(&REMOVE, result, Vec::new)
    }

    fn try_remove(&self, request: &Handle<Request>) -> Result<Response> {
        if !self.is_csrf_valid(request)? {
            return invalid_csrf_token();
        }
        if let Some(denied) = self.deny_anonymous_upload()? {
            return Ok(denied);
        }
        let payload = request.with_mut(Request::to_array)?;
        let Ok(policy) = self.payload_policy(&payload)? else {
            return invalid_policy();
        };
        let context = self.get_upload_context(policy.as_ref())?;
        let upload = get_string(&payload, "token")
            .map(|token| {
                self.token_handler
                    .resolve(Some(token.as_bytes()), Some(&context))
            })
            .transpose()?
            .flatten();
        let Some(upload) = upload else {
            return error("Invalid or expired upload token", 404);
        };
        upload.delete()?;
        success()
    }

    /// The `catch` blocks of an endpoint.
    fn answer(
        &self,
        endpoint: &Endpoint,
        result: Result<Response>,
        context: impl FnOnce() -> Context,
    ) -> Result<Response> {
        let failure = match result {
            Ok(response) => return Ok(response),
            Err(failure) => failure,
        };
        let kind = match &failure {
            Error::UploadSessionNotFound(_) => Some(Expected::MissingSession),
            Error::InvalidArgument(_) | Error::Validation { .. } => Some(Expected::InvalidUpload),
            Error::HttpFoundation(error) if error.is_a(REQUEST_EXCEPTION) => {
                Some(Expected::MalformedRequest)
            }
            _ => None,
        };
        match kind.filter(|kind| endpoint.expected.contains(kind)) {
            Some(Expected::MissingSession) => error("Upload session not found", 404),
            Some(Expected::InvalidUpload) => error(&failure.message(), 400),
            Some(Expected::MalformedRequest) => error("Malformed request body", 400),
            None => {
                if let Some(logger) = &self.logger {
                    let mut entries = vec![("message".to_owned(), failure.message().into())];
                    entries.insert(
                        0,
                        (
                            "exception".to_owned(),
                            ContextValue::Exception(Arc::new(failure)),
                        ),
                    );
                    entries.extend(context());
                    logger.error(endpoint.failure, entries);
                }
                error("Internal server error", 500)
            }
        }
    }

    fn completed_response(
        &self,
        result: &UploadedFile,
        context: &UploadContext,
    ) -> Result<Response> {
        json(php_array! {
            "success" => true,
            "uploadId" => result.get_id(),
            "token" => self.token_handler.generate(result, Some(context))?,
            "meta" => php_array! {
                "filename" => result.get_client_original_name().clone(),
                "mimeType" => result.get_mime_type().clone(),
                "size" => result.get_size(),
            },
        })
    }

    fn is_initialization_rate_limited(&self, request: &Handle<Request>) -> Result<bool> {
        let Some(factory) = &self.init_rate_limiter else {
            return Ok(false);
        };
        let client = request.with_mut(Request::get_client_ip)?;
        let client = client.map_or_else(
            || "anonymous".to_owned(),
            |ip| ip.to_string_lossy().into_owned(),
        );
        Ok(!factory.create(Some(&client))?.consume(1)?.is_accepted())
    }

    /// `denyAnonymousUpload()`: refuses an upload that belongs to nobody.
    ///
    /// Without an owner and a tenant all visitors share one context, and one
    /// of them can use its whole quota.
    fn deny_anonymous_upload(&self) -> Result<Option<Response>> {
        if self.anonymous_uploads == AnonymousUploads::Allowed
            || !self.context_resolver.resolve()?.is_anonymous()
        {
            return Ok(None);
        }
        if let Some(logger) = &self.logger {
            logger.warning(
                "Rejected an upload that has neither an owner nor a tenant. Authenticate the request, register an UploadContextResolverInterface, or set \"ux_upload.allow_anonymous\" to true to accept anonymous uploads.",
                Vec::new(),
            );
        }
        error("Anonymous uploads are disabled", 403).map(Some)
    }

    fn is_csrf_valid(&self, request: &Handle<Request>) -> Result<bool> {
        let Some(manager) = &self.csrf_token_manager else {
            return Ok(true);
        };
        let token = header(request, "X-CSRF-Token");
        let token = token.map(|token| token.to_string_lossy().into_owned());
        Ok(manager.is_token_valid(&CsrfToken::new("ux_upload", token.as_deref()))?)
    }

    fn payload_policy(
        &self,
        payload: &PhpArray,
    ) -> Result<StdResult<Option<UploadPolicy>, InvalidPolicy>> {
        match get(payload, "policyToken") {
            None => Ok(Ok(None)),
            Some(Value::String(token)) => self.policy(Some(&token.to_string_lossy())),
            Some(_) => Ok(Err(InvalidPolicy)),
        }
    }

    fn policy(
        &self,
        token: Option<&str>,
    ) -> Result<StdResult<Option<UploadPolicy>, InvalidPolicy>> {
        let Some(token) = token else {
            return Ok(Ok(None));
        };
        let policy = self
            .policy_signer
            .as_ref()
            .map(|signer| signer.resolve(token.as_bytes()))
            .transpose()?
            .flatten();
        Ok(policy.map(Some).ok_or(InvalidPolicy))
    }

    /// The uploader of the policy, else the one that the client names.
    fn requested_uploader(
        &self,
        policy: Option<&UploadPolicy>,
        requested: Option<&str>,
    ) -> Result<Arc<dyn UploaderInterface>> {
        self.resolve_uploader(policy.map_or(requested, |policy| Some(&policy.uploader)))
    }

    fn resolve_uploader(&self, name: Option<&str>) -> Result<Arc<dyn UploaderInterface>> {
        let name = name.unwrap_or("default");
        if let Some(uploaders) = &self.uploaders
            && let Some(uploader) = uploaders.find(name)?
        {
            return Ok(uploader);
        }
        if name == "default" {
            return Ok(Arc::clone(&self.uploader));
        }
        Err(Error::InvalidArgument(format!(
            "Unknown uploader \"{name}\"."
        )))
    }

    fn resolve_uploader_for_upload(&self, upload_id: &str) -> Result<Arc<dyn UploaderInterface>> {
        let metadata = self
            .storage
            .get_metadata(upload_id)?
            .ok_or_else(|| Error::UploadSessionNotFound(upload_id.to_owned()))?;
        self.resolve_uploader(get_text(&metadata, "uploader").as_deref())
    }

    fn get_upload_context(&self, policy: Option<&UploadPolicy>) -> Result<UploadContext> {
        let mut context = self.context_resolver.resolve()?;
        if let Some(field_name) = policy.and_then(|policy| policy.field_name.as_ref()) {
            context.field_name = Some(field_name.clone());
        }
        Ok(context)
    }
}

/// `new JsonResponse($data, $status)`.
fn json_with(data: PhpArray, status: i64) -> Result<Response> {
    let headers: [(&str, &str); 0] = [];
    Ok(JsonResponse::new(Value::Array(data), status, headers, false)?.into())
}

fn json(data: PhpArray) -> Result<Response> {
    json_with(data, 200)
}

fn success() -> Result<Response> {
    json(php_array! { "success" => true })
}

fn error(message: &str, status: i64) -> Result<Response> {
    json_with(php_array! { "error" => message }, status)
}

fn invalid_csrf_token() -> Result<Response> {
    error("Invalid CSRF token", 403)
}

fn invalid_policy() -> Result<Response> {
    error("Invalid or expired upload policy", 403)
}

fn wrong_context() -> Result<Response> {
    error("Upload does not belong to the current upload context", 403)
}

fn string_field<'a>(name: &str, value: &'a Value) -> Result<&'a PhpString> {
    match value {
        Value::String(string) => Ok(string),
        _ => Err(Error::InvalidArgument(format!(
            "The \"{name}\" field must be a string."
        ))),
    }
}

/// The `config` of a session, for the client.
fn session_config(pending: &PendingUpload) -> PhpArray {
    php_array! {
        "totalChunks" => pending.total_chunks,
        "chunkSize" => pending.chunk_size,
        "compression" => pending.compression,
        "parallel" => pending.parallel,
    }
}

/// Whether the session has the owner, the tenant and the field of
/// `context`.
fn belongs_to(metadata: &PhpArray, context: &UploadContext) -> bool {
    context.matches(
        get_text(metadata, "ownerId").as_deref(),
        get_text(metadata, "tenantId").as_deref(),
        get_text(metadata, "field").as_deref(),
    )
}

/// The error for a file that is too large for one request.
fn direct_size_error(file: &HttpUploadedFile, file_size: i64, chunk_size: i64) -> Option<String> {
    if file_size > chunk_size {
        return Some(format!(
            "Direct upload size {file_size} bytes exceeds the single-request limit of {chunk_size} bytes."
        ));
    }
    let limit = (chunk_size + 64 * 1024).max(with_tolerance(chunk_size));
    let transmitted = file.file().get_size().ok().flatten();
    transmitted.is_none_or(|size| size > limit).then(|| {
        format!("Direct upload body exceeds the single-request limit of {chunk_size} bytes.")
    })
}

/// A chunk size and 10 percent, for what a compression adds.
const fn with_tolerance(chunk_size: i64) -> i64 {
    chunk_size + chunk_size.saturating_add(9) / 10
}

fn nullable_string(fields: &InputBag, key: &str) -> Result<Option<String>> {
    Ok(match fields.get(key, Value::Null)? {
        Value::String(string) if !string.is_empty() => Some(string.to_string_lossy().into_owned()),
        _ => None,
    })
}

fn header(request: &Handle<Request>, name: &str) -> Option<PhpString> {
    request.with(|request| request.headers().get(name, None))
}

fn status(uploader: &dyn UploaderInterface, upload_id: &str) -> Result<Response> {
    let progress = uploader.get_progress(upload_id)?;
    json(php_array! {
        "progress" => php_array! {
            "storedChunks" => progress.stored_chunks,
            "totalChunks" => progress.total_chunks,
            "percentComplete" => progress.percent_complete,
            "chunkIndices" => PhpArray::list(progress.chunk_indices.into_iter().map(Value::Int)),
        },
    })
}

fn chunk(
    request: &Handle<Request>,
    uploader: &dyn UploaderInterface,
    upload_id: &str,
) -> Result<Response> {
    let header = |name| header(request, name);
    let chunk_index = header("X-Chunk-Index")
        .filter(|index| is_numeric(index.as_bytes()))
        .ok_or_else(|| Error::InvalidArgument("Missing X-Chunk-Index header.".to_owned()))?;
    // Before the body is read.
    let max_chunk_size = uploader.get_config().chunk_size;
    let content_length = header("Content-Length").map(|length| to_int(&Value::String(length)));
    if let Some(length) = content_length.filter(|&length| length > max_chunk_size * 2) {
        return Err(Error::InvalidArgument(format!(
            "Content-Length {length} bytes exceeds maximum allowed chunk size of {max_chunk_size} bytes."
        )));
    }
    let digest = header("X-Chunk-Digest")
        .filter(|digest| !digest.is_empty())
        .map(|digest| digest.to_string_lossy().into_owned());
    let compressed = header("Content-Encoding")
        .is_some_and(|encoding| encoding.as_bytes().eq_ignore_ascii_case(b"gzip"));
    let content = match request.with_mut(|request| request.get_content(false))? {
        ContentValue::String(content) => content,
        ContentValue::Resource(_) => PhpString::default(),
    };
    let length = i64::try_from(content.len()).unwrap_or(i64::MAX);
    if length.saturating_mul(10) > max_chunk_size.saturating_mul(11) {
        return Err(Error::InvalidArgument(format!(
            "Chunk size {length} bytes exceeds maximum allowed chunk size of {max_chunk_size} bytes."
        )));
    }
    let chunk = ChunkData {
        data: content.as_bytes(),
        digest: digest.as_deref(),
        compressed,
    };
    uploader.store_chunk(upload_id, to_int(&Value::String(chunk_index)), chunk)?;
    success()
}

impl fmt::Debug for UploadController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UploadController")
            .field("anonymous_uploads", &self.anonymous_uploads)
            .finish_non_exhaustive()
    }
}
