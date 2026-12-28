//! Port of `Symfony\UX\LiveComponent\LiveResponse`: what a `LiveAction`
//! returns to ask the browser for a download or the component's removal.
//!
//! `$content` (`string|\SplFileInfo|resource|\Closure`) is a [`Content`].
//! A value of another type is [`Content::Other`], which `downloadFile()`
//! rejects as upstream does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/LiveResponse.php

use std::fs;

use php_value::object::Closure;
use php_value::path::{basename, to_path};
use php_value::stream::Resource;
use php_value::string::trim;
use php_value::{PhpArray, PhpObject, PhpString, Thrown, Value};

/// `LiveResponse::class`.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\LiveResponse";

/// `self::DEFAULT_CONTENT_TYPE`.
const DEFAULT_CONTENT_TYPE: &str = "application/octet-stream";

/// An `\SplFileInfo` (or `\SplFileObject`) on a path, or an
/// `\SplTempFileObject` (`php://temp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplFileInfo {
    path: Vec<u8>,
}

impl SplFileInfo {
    /// `new \SplFileInfo($path)` or `new \SplFileObject($path)`.
    pub fn new(path: impl Into<Vec<u8>>) -> Self {
        Self { path: path.into() }
    }

    /// `new \SplTempFileObject()`: its path is `php://temp`.
    #[must_use]
    pub fn temp() -> Self {
        Self::new(b"php://temp".to_vec())
    }

    /// `getPathname()`.
    #[must_use]
    pub fn get_pathname(&self) -> &[u8] {
        &self.path
    }

    /// `getBasename()`.
    #[must_use]
    pub fn get_basename(&self) -> &[u8] {
        basename(&self.path)
    }

    /// `isFile()`.
    #[must_use]
    pub fn is_file(&self) -> bool {
        to_path(&self.path).is_some_and(|path| path.is_file())
    }

    /// `getSize()`, when the file can be stat'ed.
    #[must_use]
    pub fn get_size(&self) -> Option<i64> {
        let path = to_path(&self.path)?;
        let len = fs::metadata(path).ok()?.len();
        i64::try_from(len).ok()
    }
}

/// `string|\SplFileInfo|resource|\Closure`, or another value.
#[derive(Debug, Clone)]
pub enum Content {
    /// A string: the contents (never a path).
    String(PhpString),
    /// A file.
    File(SplFileInfo),
    /// A stream.
    Resource(Resource),
    /// A closure that echoes the contents or returns an iterable.
    Closure(Closure),
    /// Any other value, which `downloadFile()` rejects.
    Other(Value),
}

impl From<Value> for Content {
    fn from(value: Value) -> Self {
        match value {
            Value::String(s) => Self::String(s),
            Value::Resource(r) => Self::Resource(r),
            Value::Object(ref o) => o.downcast_ref::<Closure>().map_or_else(
                || Self::Other(value.clone()),
                |closure| Self::Closure(closure.clone()),
            ),
            other => Self::Other(other),
        }
    }
}

impl From<&str> for Content {
    fn from(value: &str) -> Self {
        Self::String(PhpString::from(value))
    }
}

/// `final class LiveResponse`.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "the flags of the PHP class")]
pub struct LiveResponse {
    /// `$content`.
    pub content: Option<Content>,
    /// `$filename`.
    pub filename: Option<String>,
    /// `$contentType`.
    pub content_type: Option<String>,
    /// `$size`.
    pub size: Option<i64>,
    /// `$url`.
    pub url: Option<String>,
    remove: bool,
    no_render: bool,
}

impl LiveResponse {
    const fn new() -> Self {
        Self {
            content: None,
            filename: None,
            content_type: None,
            size: None,
            url: None,
            remove: false,
            no_render: false,
        }
    }

    /// `LiveResponse::remove()`: takes the component off the page after
    /// its final re-render.
    #[must_use]
    pub const fn remove() -> Self {
        let mut response = Self::new();
        response.remove = true;
        response
    }

    /// `LiveResponse::noRender()`: updates the state of the component
    /// without rendering its template.
    ///
    /// Only an empty element is sent back, with the live attributes of the
    /// root element: the new props and the usual `LiveComponent` events. The
    /// HTML on the page is not updated until the next render, so the action
    /// should only change state that the template does not show. Fields bound
    /// with `data-model` are still updated by the browser. Child components do
    /// not get new props from the parent until the parent renders.
    #[must_use]
    pub const fn no_render() -> Self {
        let mut response = Self::new();
        response.no_render = true;
        response
    }

    /// `LiveResponse::downloadUrl($url)`: points the browser at a URL it
    /// downloads itself.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` if `$url` is empty.
    pub fn download_url(url: &str) -> Result<Self, Thrown> {
        if trim(url.as_bytes()).is_empty() {
            return Err(invalid_argument("The download URL cannot be empty."));
        }

        let mut response = Self::new();
        response.url = Some(url.to_owned());
        Ok(response)
    }

    /// `LiveResponse::downloadFile($content, $filename, $contentType,
    /// $size)`: sends a file along with the re-rendered component.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` if `$content` is of an unsupported
    /// type, if `$filename` is missing or blank, if `$size` contradicts
    /// the actual size, or if `$contentType` contains a line break.
    pub fn download_file(
        content: impl Into<Content>,
        filename: Option<&str>,
        content_type: Option<&str>,
        size: Option<i64>,
    ) -> Result<Self, Thrown> {
        let content = content.into();
        let mut filename = filename.map(str::to_owned);
        let mut deduced_size = None;

        match &content {
            Content::String(s) => {
                deduced_size = i64::try_from(s.as_bytes().len()).ok();
            }
            Content::File(file) => {
                // SplFileObject::__toString() returns the current line, so the basename must come
                // from the path, and getSize() throws on a stream-backed object
                if filename.is_none() {
                    filename = Some(String::from_utf8_lossy(file.get_basename()).into_owned());
                }
                deduced_size = if file.is_file() {
                    file.get_size()
                } else {
                    None
                };
            }
            Content::Resource(_) | Content::Closure(_) => {}
            Content::Other(value) => {
                return Err(invalid_argument(&format!(
                    "The content must be a string, an \\SplFileInfo, a resource or a closure, \"{}\" given.",
                    value.debug_type()
                )));
            }
        }

        let Some(filename) = filename.filter(|f| !trim(f.as_bytes()).is_empty()) else {
            return Err(invalid_argument(
                "A filename is required, and can only be omitted when the content is an \\SplFileInfo.",
            ));
        };

        if let (Some(deduced_size), Some(size)) = (deduced_size, size)
            && size != deduced_size
        {
            // an inexact Content-Length truncates the response or leaves the client waiting
            return Err(invalid_argument(&format!(
                "The given size ({size}) does not match the actual content size ({deduced_size})."
            )));
        }

        let content_type = content_type.unwrap_or(DEFAULT_CONTENT_TYPE);

        if content_type.contains(['\r', '\n']) {
            return Err(invalid_argument(
                "The content type cannot contain a line break.",
            ));
        }

        Ok(Self {
            content: Some(content),
            filename: Some(filename),
            content_type: Some(content_type.to_owned()),
            size: size.or(deduced_size),
            url: None,
            remove: false,
            no_render: false,
        })
    }

    /// `isDownloadUrl()`: whether the browser fetches the file itself.
    #[must_use]
    pub const fn is_download_url(&self) -> bool {
        self.url.is_some()
    }

    /// `isRemove()`: whether the component leaves the page instead of
    /// being re-rendered.
    #[must_use]
    pub const fn is_remove(&self) -> bool {
        self.remove
    }

    /// `isNoRender()`: whether only an empty element with the live
    /// attributes is sent back, instead of the rendered template.
    #[must_use]
    pub const fn is_no_render(&self) -> bool {
        self.no_render
    }
}

/// `LiveResponse` as the PHP object a `LiveAction` returns (the
/// controller result `onKernelView()` reads).
impl PhpObject for LiveResponse {
    fn class(&self) -> &str {
        CLASS
    }

    /// `(array) $liveResponse`: the public properties (a `$content` that
    /// is not a string as `null`) and the private `$remove` and `$noRender`.
    fn properties(&self) -> PhpArray {
        let optional =
            |value: Option<&String>| value.map_or(Value::Null, |v| Value::from(v.as_str()));
        let mut array = PhpArray::new();
        array.insert(
            "content",
            match &self.content {
                Some(Content::String(s)) => Value::String(s.clone()),
                Some(Content::Resource(r)) => Value::Resource(r.clone()),
                Some(Content::Other(value)) => value.clone(),
                _ => Value::Null,
            },
        );
        array.insert("filename", optional(self.filename.as_ref()));
        array.insert("contentType", optional(self.content_type.as_ref()));
        array.insert("size", self.size.map_or(Value::Null, Value::Int));
        array.insert("url", optional(self.url.as_ref()));
        array.insert(
            format!("\0{CLASS}\0remove").as_str(),
            Value::Bool(self.remove),
        );
        array.insert(
            format!("\0{CLASS}\0noRender").as_str(),
            Value::Bool(self.no_render),
        );
        array
    }
}

/// `new \InvalidArgumentException($message)`.
fn invalid_argument(message: &str) -> Thrown {
    Thrown::new("InvalidArgumentException", message, 0)
}
