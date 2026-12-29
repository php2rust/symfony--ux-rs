//! What the test classes share: stubs of the interfaces, and short forms
//! of PHP's functions.
//!
//! Upstream: none

pub mod filesystem;

use std::result::Result as StdResult;
use std::sync::{Arc, Mutex};
use std::{mem, ptr};

use php_hash::Output;
use php_value::json::{decode_assoc, encode};
use php_value::random::random_bytes;
use php_value::stream::{Resource, stream_get_contents};
use php_value::url::{bin2hex, http_build_query};
use php_value::{Handle, Key, PhpArray, PhpString, Value};
use psr_log::{Context, LogLevel, LoggerInterface};
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::uri_signer::{Expiration, UriSigner};
use symfony_routing::url_generator::ReferenceType;
use symfony_security_csrf::csrf_token::CsrfToken;
use symfony_security_csrf::csrf_token_manager_interface::CsrfTokenManagerInterface;
use symfony_security_csrf::exception::Error as CsrfError;
use symfony_ux_upload::exception::{Error, Result};
use symfony_ux_upload::security::UploadContext;
use symfony_ux_upload::storage::{AssembledUpload, ChunkWriteResult, Content, StorageInterface};
use symfony_ux_upload::upload::{PendingUpload, UploadProgress, UploadedFile};
use symfony_ux_upload::uploader_interface::{
    ChunkData, NewUpload, UploaderConfig, UploaderInterface,
};
use symfony_ux_upload::uploader_locator::UploaderLocator;
use symfony_ux_upload::url::{UploadUrlGeneratorInterface, UrlGenerator};

/// `new UriSigner($secret)`.
pub fn uri_signer(secret: &str) -> Arc<UriSigner> {
    Arc::new(UriSigner::new(secret, None, None, None).unwrap())
}

/// `substr($signer->sign('?'.$query, $expiresAt), 1)`.
pub fn signed_query(signer: &UriSigner, query: &str, expires_at: i64) -> Vec<u8> {
    let uri = format!("?{query}");
    let expiration = Expiration::Timestamp(expires_at);
    let token = signer.sign(uri.as_bytes(), Some(&expiration), None);
    token.unwrap().as_bytes()[1..].to_vec()
}

/// `http_build_query($data)`.
pub fn query(data: &PhpArray) -> String {
    String::from_utf8(http_build_query(data, b"&").unwrap()).unwrap()
}

/// `hash($algorithm, $data)`.
pub fn hash(algorithm: &str, data: &[u8]) -> String {
    let hash = php_hash::hash(algorithm.as_bytes(), data, Output::Hex).unwrap();
    hash.to_string_lossy().into_owned()
}

/// `bin2hex(random_bytes(8))`.
pub fn random_id() -> String {
    String::from_utf8(bin2hex(&random_bytes(8).unwrap())).unwrap()
}

/// `stream_get_contents($stream)`.
pub fn contents(stream: &Resource) -> Vec<u8> {
    let contents = stream_get_contents(stream, None, -1).unwrap();
    contents.unwrap().as_bytes().to_vec()
}

/// The bytes of a string or a stream.
pub fn bytes(content: Content) -> Vec<u8> {
    match content {
        Content::Bytes(bytes) => bytes,
        Content::Stream(stream) => contents(&stream),
    }
}

/// `json_decode($json, true, flags: \JSON_THROW_ON_ERROR)`, which must
/// give an array.
pub fn json(text: impl AsRef<[u8]>) -> PhpArray {
    match decode_assoc(text.as_ref(), 512, false).expect("the JSON is valid") {
        Value::Array(array) => array,
        value => panic!("not an array: {value:?}"),
    }
}

/// `assertSame($expected, $actual)` of two uploads: they are one object.
#[track_caller]
pub fn assert_same_upload(expected: &UploadedFile, actual: &UploadedFile) {
    assert!(ptr::eq(
        expected.get_storage_path(),
        actual.get_storage_path()
    ));
}

/// `assertSame($expected, $actual)` of two values.
#[track_caller]
pub fn assert_same(expected: impl Into<Value>, actual: impl Into<Value>) {
    let (expected, actual) = (expected.into(), actual.into());
    assert!(
        expected.identical(&actual),
        "{actual:?}\nis not {expected:?}"
    );
}

/// `expects($this->never())`: no call.
pub const NO_CALLS: [String; 0] = [];

/// What a method of a [`StubStorage`] does.
type Stub<R> = Option<Box<dyn Fn(&str) -> Result<R> + Send + Sync>>;

/// `createStub(StorageInterface::class)` and
/// `createMock(StorageInterface::class)`: the configured methods, and the
/// calls as `method(argument)`.
#[derive(Default)]
pub struct StubStorage {
    /// `method('read')`; without it, a test must not read.
    pub read: Stub<Content>,
    /// `method('getMetadata')`.
    pub metadata: Stub<Option<PhpArray>>,
    /// `method($name)->willThrowException(new \RuntimeException($message))`.
    pub failures: Vec<(&'static str, &'static str)>,
    pub log: Mutex<Vec<String>>,
}

impl StubStorage {
    /// A stub whose `read()` returns `content`.
    pub fn reading(content: &'static str) -> Arc<Self> {
        Self::with_read(move |_| Ok(content.into()))
    }

    /// A stub with a `read()`.
    pub fn with_read(read: impl Fn(&str) -> Result<Content> + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            read: Some(Box::new(read)),
            ..Self::default()
        })
    }

    /// The calls until now.
    pub fn calls(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    /// A stub of which one method throws a `\RuntimeException`.
    pub fn failing(method: &'static str, message: &'static str) -> Arc<Self> {
        Arc::new(Self {
            failures: vec![(method, message)],
            ..Self::default()
        })
    }

    fn call(&self, method: &str, argument: &str) -> Result<()> {
        let call = format!("{method}({argument})");
        self.log.lock().unwrap().push(call);
        match self.failures.iter().find(|(name, _)| *name == method) {
            Some((_, message)) => Err(Error::thrown("RuntimeException", *message)),
            None => Ok(()),
        }
    }
}

impl StorageInterface for StubStorage {
    fn write(&self, path: &str, _content: Content) -> Result<()> {
        self.call("write", path)
    }

    fn read(&self, path: &str) -> Result<Content> {
        self.call("read", path)?;
        self.read.as_ref().expect("read() is not configured")(path)
    }

    fn delete(&self, path: &str) -> Result<()> {
        self.call("delete", path)
    }

    fn exists(&self, path: &str) -> Result<bool> {
        self.call("exists", path)?;
        Ok(false)
    }

    fn initiate(&self, upload_id: &str, _metadata: &PhpArray) -> Result<()> {
        self.call("initiate", upload_id)
    }

    fn store_chunk(
        &self,
        upload_id: &str,
        _index: i64,
        _data: &[u8],
        _digest: &str,
    ) -> Result<ChunkWriteResult> {
        self.call("storeChunk", upload_id)?;
        Ok(ChunkWriteResult::Stored)
    }

    fn list_chunks(&self, upload_id: &str) -> Result<Vec<i64>> {
        self.call("listChunks", upload_id)?;
        Ok(Vec::new())
    }

    fn get_metadata(&self, upload_id: &str) -> Result<Option<PhpArray>> {
        self.call("getMetadata", upload_id)?;
        self.metadata
            .as_ref()
            .map_or(Ok(None), |get| get(upload_id))
    }

    fn assemble(
        &self,
        upload_id: &str,
        _hash_algorithm: Option<&str>,
        _expires_at: Option<i64>,
    ) -> Result<AssembledUpload> {
        self.call("assemble", upload_id)?;
        Ok(AssembledUpload {
            path: String::new(),
            size: 0,
            hash: None,
        })
    }

    fn complete_session(&self, upload_id: &str, _metadata: &PhpArray) -> Result<()> {
        self.call("completeSession", upload_id)
    }

    fn abort(&self, upload_id: &str) -> Result<()> {
        self.call("abort", upload_id)
    }

    fn count_pending_by_context(&self, _context: &UploadContext) -> Result<i64> {
        self.call("countPendingByContext", "")?;
        Ok(0)
    }
}

/// `createStub(UrlGeneratorInterface::class)` with a callback.
pub struct StubUrlGenerator<F>(pub F);

impl<F: Fn(&str, &PhpArray) -> String + Send + Sync> UrlGenerator for StubUrlGenerator<F> {
    fn generate(
        &self,
        name: &str,
        parameters: PhpArray,
        _reference_type: ReferenceType,
    ) -> Result<String> {
        Ok(self.0(name, &parameters))
    }
}

/// `createStub(UploadUrlGeneratorInterface::class)` with the URL.
pub struct StubUploadUrlGenerator(pub &'static str);

impl UploadUrlGeneratorInterface for StubUploadUrlGenerator {
    fn generate_upload_url(&self, _upload_id: &str) -> Result<String> {
        Ok(self.0.to_owned())
    }

    fn verify_request(&self, _request: &mut Request) -> Result<bool> {
        Ok(false)
    }
}

/// `createStub(CsrfTokenManagerInterface::class)`: it gives one token, and
/// only that one is valid. By default no token is valid.
#[derive(Debug, Default)]
pub struct StubCsrfTokenManager {
    id: &'static str,
    value: Option<&'static str>,
}

impl StubCsrfTokenManager {
    pub const fn new(id: &'static str, value: &'static str) -> Self {
        Self {
            id,
            value: Some(value),
        }
    }
}

impl CsrfTokenManagerInterface for StubCsrfTokenManager {
    fn get_token(&self, _token_id: &str) -> StdResult<CsrfToken, CsrfError> {
        Ok(CsrfToken::new(self.id, self.value))
    }

    fn refresh_token(&self, _token_id: &str) -> StdResult<CsrfToken, CsrfError> {
        panic!("no call is expected")
    }

    fn remove_token(&self, _token_id: &str) -> StdResult<Option<String>, CsrfError> {
        panic!("no call is expected")
    }

    fn is_token_valid(&self, token: &CsrfToken) -> StdResult<bool, CsrfError> {
        Ok(token.get_id() == self.id && Some(token.get_value()) == self.value)
    }
}

/// `createStub(UploaderInterface::class)`: only the configuration.
pub struct StubUploader {
    pub config: UploaderConfig,
    /// `method('uploadDirect')->willThrowException(new
    /// \RuntimeException($message))`.
    pub direct_failure: Option<&'static str>,
}

impl StubUploader {
    pub const fn new(config: UploaderConfig) -> Self {
        Self {
            config,
            direct_failure: None,
        }
    }
}

impl UploaderInterface for StubUploader {
    fn get_name(&self) -> &'static str {
        "default"
    }

    fn get_config(&self) -> &UploaderConfig {
        &self.config
    }

    fn initialize_upload(&self, _upload: NewUpload<'_>) -> Result<PendingUpload> {
        panic!("no call is expected")
    }

    fn upload_direct(&self, _upload: NewUpload<'_>, _data: ChunkData<'_>) -> Result<UploadedFile> {
        let message = self.direct_failure.expect("no call is expected");
        Err(Error::thrown("RuntimeException", message))
    }

    fn store_chunk(&self, _upload_id: &str, _index: i64, _chunk: ChunkData<'_>) -> Result<()> {
        panic!("no call is expected")
    }

    fn complete_upload(&self, _upload_id: &str) -> Result<UploadedFile> {
        panic!("no call is expected")
    }

    fn cancel_upload(&self, _upload_id: &str) -> Result<()> {
        panic!("no call is expected")
    }

    fn get_progress(&self, _upload_id: &str) -> Result<UploadProgress> {
        panic!("no call is expected")
    }
}

/// `tests/Fixtures/files/valid_image.png`: an image of one pixel.
pub const VALID_IMAGE: &[u8] = b"\x89PNG\r\n\x1a\n\
\0\0\0\x0dIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\
\0\0\0\x0dIDATx\xdacd\xf8\xcfP\x0f\0\x03\x86\x01\x80Z4}k\
\0\0\0\0IEND\xaeB`\x82";

/// A PNG image of one pixel, which the form tests submit.
pub const PIXEL: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\
\xc4\x89\0\0\0\rIDATx\x9cc\xf8\xcf\xc0\xf0\x1f\0\x05\0\x01\xff\x89\x99=\x1d\0\0\0\0IEND\xaeB`\x82";

/// A container that has the uploader under each name.
pub struct AnyName(pub Arc<dyn UploaderInterface>);

impl UploaderLocator for AnyName {
    fn find(&self, _name: &str) -> Result<Option<Arc<dyn UploaderInterface>>> {
        Ok(Some(Arc::clone(&self.0)))
    }
}

/// A logger that keeps the records: the level, the message and the context.
#[derive(Default)]
pub struct TestLogger(Mutex<Vec<(LogLevel, String, Context)>>);

impl TestLogger {
    /// The records until now, which leave the logger.
    pub fn take(&self) -> Vec<(LogLevel, String, Context)> {
        mem::take(&mut self.0.lock().unwrap())
    }

    /// The levels of the records until now.
    pub fn levels(&self) -> Vec<LogLevel> {
        let records = self.0.lock().unwrap();
        records.iter().map(|(level, ..)| *level).collect()
    }
}

impl LoggerInterface for TestLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        let record = (level, message.to_owned(), context);
        self.0.lock().unwrap().push(record);
    }
}

/// `expectException($class)` of this package, by its short name, and
/// `expectExceptionMessage($message)`.
#[track_caller]
pub fn assert_exception<T>(result: Result<T>, class: &str, message: &str) {
    let error = result.err().expect("an exception");
    let class = format!("Symfony\\UX\\Upload\\Exception\\{class}");
    assert_eq!(error.class(), Some(&*class), "{error}");
    assert!(error.message().contains(message), "{error}");
}

/// `new ServiceLocator($services)`.
pub fn locator(services: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    let entries = services.into_iter().map(|(name, service)| {
        let entry = LocatorEntry::new(move |_| Ok(service.clone()));
        (name.to_owned(), entry)
    });
    ServiceLocator::new(entries.collect()).into_value()
}

/// `Request::create($url, $method)`.
pub fn request(url: &str, method: &str) -> Handle<Request> {
    let create = Create {
        method: Some(method.into()),
        ..Create::default()
    };
    Handle::new(Request::create_with(url, create).unwrap())
}

/// `json_encode($data, \JSON_THROW_ON_ERROR)`.
pub fn json_encode(data: impl Into<Value>) -> String {
    let encoded = encode(&data.into(), 0, 512).unwrap();
    encoded.json.expect("the data has a JSON form")
}

/// `$array[$key] ?? null`.
pub fn field(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

/// `(string) $value`.
pub fn text(value: Option<&Value>) -> String {
    let text: PhpString = value.and_then(Value::to_php_string).unwrap_or_default();
    text.to_string_lossy().into_owned()
}
