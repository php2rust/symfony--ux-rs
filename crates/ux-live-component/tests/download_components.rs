//! The method bodies of the download fixture components
//! (`DownloadFileComponent`, `DownloadFromDefaultActionComponent`):
//! actions that return a `LiveResponse` download, a redirect, or nothing.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "method bodies are shared by the objects of a class (Arc)"
)]

use std::fs;
use std::path::Path;
use std::sync::Arc;

use php_value::object::Closure;
use php_value::ops::to_int;
use php_value::reflection::PropertyStore;
use php_value::{Handle, PhpString, Thrown, Value, php_array, stream as php_stream};
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::echo;
use symfony_ux_live_component::component_tools_trait::ComponentToolsTrait;
use symfony_ux_live_component::live_response::{Content, LiveResponse, SplFileInfo};

use crate::kernel_components::Tools;
use crate::live_fixtures::Body;

/// `__DIR__.'/../files/foo.json'`.
fn foo_json() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/files/foo.json")
        .to_string_lossy()
        .into_owned()
}

/// A response that a controller returns (`ControllerResult::Response`),
/// as a value of a fixture method.
#[derive(Debug)]
pub struct ResponseValue(pub Handle<Response>);

impl php_value::PhpObject for ResponseValue {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\HttpFoundation\\Response"
    }

    fn properties(&self) -> php_value::PhpArray {
        php_value::PhpArray::new()
    }
}

/// `++$this->downloadCount`.
fn count(store: &PropertyStore) {
    let count = store.get("downloadCount").as_ref().map_or(0, to_int);
    store.set("downloadCount", Value::Int(count + 1));
}

/// `return $response` (a `LiveResponse` object).
fn live(response: Result<LiveResponse, Thrown>) -> Result<Value, Thrown> {
    response.map(Value::new_object)
}

/// `LiveResponse::downloadFile($content, $filename, $contentType, $size)`.
fn download(
    content: impl Into<Content>,
    filename: Option<&str>,
    content_type: Option<&str>,
    size: Option<i64>,
) -> Result<Value, Thrown> {
    live(LiveResponse::download_file(
        content,
        filename,
        content_type,
        size,
    ))
}

fn body(
    f: impl Fn(&PropertyStore, &[Value]) -> Result<Value, Thrown> + Send + Sync + 'static,
) -> Body {
    Arc::new(f)
}

fn unreadable(path: &str) -> Thrown {
    Thrown::new(
        "ErrorException",
        format!("file_get_contents({path}): Failed to open stream"),
        0,
    )
}

/// `DownloadFileComponent`'s methods that return a string or a file.
fn buffered() -> Vec<(&'static str, Body)> {
    vec![
        (
            "download",
            body(|store, _| {
                count(store);
                let path = foo_json();
                let contents = fs::read(&path).map_err(|_| unreadable(&path))?;
                download(
                    Value::String(PhpString::from(contents)),
                    Some("foo.json"),
                    Some("application/json"),
                    None,
                )
            }),
        ),
        (
            "downloadWithoutContentType",
            body(|_, _| download("plain content", Some("notes.txt"), None, None)),
        ),
        (
            "downloadNonAsciiFilename",
            body(|_, _| {
                download(
                    "résumé content",
                    Some("résumé.txt"),
                    Some("text/plain"),
                    None,
                )
            }),
        ),
        (
            "downloadBinary",
            body(|_, _| {
                // bytes that are not valid UTF-8: proves the split happens
                // before decoding
                download(
                    Value::String(PhpString::from(b"\x00\x01\x02\xFF\xFE".to_vec())),
                    Some("blob.bin"),
                    None,
                    None,
                )
            }),
        ),
        (
            "downloadEmpty",
            body(|_, _| download("", Some("empty.txt"), Some("text/plain"), None)),
        ),
        (
            "downloadFromSplFileInfo",
            body(|_, _| {
                download(
                    Content::File(SplFileInfo::new(foo_json())),
                    None,
                    None,
                    None,
                )
            }),
        ),
    ]
}

/// `DownloadFileComponent`'s methods that stream.
fn streamed() -> Vec<(&'static str, Body)> {
    vec![
        (
            "streamFromResource",
            body(|store, _| {
                count(store);
                let path = foo_json();
                let size = fs::metadata(&path)
                    .ok()
                    .and_then(|m| i64::try_from(m.len()).ok());
                let resource = php_stream::fopen(path.as_bytes(), b"r")
                    .ok()
                    .flatten()
                    .ok_or_else(|| unreadable(&path))?;
                download(
                    Content::Resource(resource),
                    Some("foo.json"),
                    Some("application/json"),
                    size,
                )
            }),
        ),
        (
            "streamFromClosure",
            body(|_, _| {
                let closure = Closure::new(|_| {
                    echo("chunk-1");
                    echo("chunk-2");
                    Value::Null
                });
                download(
                    Content::Closure(closure),
                    Some("chunks.txt"),
                    Some("text/plain"),
                    None,
                )
            }),
        ),
        (
            "streamFromGenerator",
            body(|_, _| {
                // the generator's values
                let closure = Closure::new(|_| Value::Array(php_array!["part-1", "part-2"]));
                download(
                    Content::Closure(closure),
                    Some("generated.txt"),
                    Some("text/plain"),
                    None,
                )
            }),
        ),
        (
            "streamBinaryWithoutSize",
            body(|_, _| {
                let resource = php_stream::fopen(b"php://memory", b"r+")
                    .ok()
                    .flatten()
                    .ok_or_else(|| unreadable("php://memory"))?;
                php_stream::fwrite(&resource, b"\x00\x01\x02\xFF\xFE")?;
                php_stream::rewind(&resource)?;
                download(Content::Resource(resource), Some("blob.bin"), None, None)
            }),
        ),
    ]
}

/// `DownloadFileComponent`'s other methods: a download URL, the listener,
/// a redirect, no download and an exception.
fn others() -> Vec<(&'static str, Body)> {
    vec![
        (
            "downloadUrl",
            body(|store, _| {
                count(store);
                live(LiveResponse::download_url("/downloads/report.csv"))
            }),
        ),
        (
            "onRefreshRequested",
            body(|store, _| {
                count(store);
                download(
                    "from a listener",
                    Some("listener.txt"),
                    Some("text/plain"),
                    None,
                )
            }),
        ),
        (
            "downloadThenRedirect",
            body(|_, _| {
                // returning a redirect instead of a LiveResponse: the two
                // cannot be combined
                let redirect = RedirectResponse::new("/", 302, Vec::<(&str, &str)>::new())
                    .map_err(|e| Thrown::new("InvalidArgumentException", e.to_string(), 0))?;
                Ok(Value::new_object(ResponseValue(Handle::new(
                    Response::from(redirect),
                ))))
            }),
        ),
        (
            "downloadAndDispatchBrowserEvent",
            body(|store, _| {
                Tools(store)
                    .dispatch_browser_event("export:done", php_array! { "format" => "csv" });
                download(
                    "with an event",
                    Some("evented.txt"),
                    Some("text/plain"),
                    None,
                )
            }),
        ),
        (
            "noDownload",
            body(|store, _| {
                count(store);
                Ok(Value::Null)
            }),
        ),
        (
            "exception",
            body(|_, _| {
                Err(Thrown::new(
                    "RuntimeException",
                    "This action should not have been called.",
                    0,
                ))
            }),
        ),
    ]
}

/// The bodies of the download components' methods, by the component's
/// short class name.
pub fn bodies(short_name: &str) -> Vec<(&'static str, Body)> {
    match short_name {
        "DownloadFileComponent" => buffered()
            .into_iter()
            .chain(streamed())
            .chain(others())
            .collect(),
        "DownloadFromDefaultActionComponent" => vec![(
            "__invoke",
            body(|_, _| {
                download(
                    "from the default action",
                    Some("default.txt"),
                    Some("text/plain"),
                    None,
                )
            }),
        )],
        _ => Vec::new(),
    }
}
