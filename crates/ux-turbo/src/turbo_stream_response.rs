//! Port of `Symfony\UX\Turbo\TurboStreamResponse`: a response of Turbo
//! Stream actions, of type `text/vnd.turbo-stream.html` unless the
//! headers give one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/TurboStreamResponse.php

use std::ops::{Deref, DerefMut};

use php_value::{PhpArray, PhpString};
use symfony_http_foundation::exception::Error as HttpError;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;

use crate::error::{Error, Result};
use crate::helper::turbo_stream;
use crate::turbo_bundle::STREAM_MEDIA_TYPE;

/// `class TurboStreamResponse extends Response`.
#[derive(Debug, Clone)]
pub struct TurboStreamResponse(Response);

/// An HTTP foundation error as a thrown exception.
fn http_error(error: &HttpError) -> Error {
    Error::new(
        error.class().name(),
        error.message().to_string_lossy().into_owned(),
    )
}

impl TurboStreamResponse {
    /// `TurboStreamResponse::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\Turbo\\TurboStreamResponse";

    /// `new TurboStreamResponse($content, $status, $headers)`.
    ///
    /// # Errors
    ///
    /// `Response`'s errors (an invalid status code).
    pub fn new(content: Option<&str>, status: i64, headers: ResponseHeaderBag) -> Result<Self> {
        let mut response = Response::new(content, status, headers).map_err(|e| http_error(&e))?;
        if !response.headers().has("Content-Type") {
            response
                .headers_mut()
                .set(b"Content-Type", STREAM_MEDIA_TYPE, true)
                .map_err(|e| http_error(&e))?;
        }
        Ok(Self(response))
    }

    /// The response.
    #[must_use]
    pub fn into_response(self) -> Response {
        self.0
    }

    /// `$this->setContent($this->getContent().$stream)`.
    fn add(&mut self, stream: &str) -> Result<&mut Self> {
        let mut content = self
            .0
            .get_content()
            .map_or_default(|c| c.as_bytes().to_vec());
        content.extend_from_slice(stream.as_bytes());
        self.0
            .set_content(Some(PhpString::from(content)))
            .map_err(|e| http_error(&e))?;
        Ok(self)
    }

    /// `append($target, $html)`.
    ///
    /// # Errors
    ///
    /// `setContent()`'s.
    pub fn append(&mut self, target: &str, html: &str) -> Result<&mut Self> {
        self.add(&turbo_stream::append(target, html))
    }

    /// `prepend($target, $html)`.
    ///
    /// # Errors
    ///
    /// `setContent()`'s.
    pub fn prepend(&mut self, target: &str, html: &str) -> Result<&mut Self> {
        self.add(&turbo_stream::prepend(target, html))
    }

    /// `replace($target, $html, $morph)`.
    ///
    /// # Errors
    ///
    /// `setContent()`'s.
    pub fn replace(&mut self, target: &str, html: &str, morph: bool) -> Result<&mut Self> {
        self.add(&turbo_stream::replace(target, html, morph))
    }

    /// `update($target, $html, $morph)`.
    ///
    /// # Errors
    ///
    /// `setContent()`'s.
    pub fn update(&mut self, target: &str, html: &str, morph: bool) -> Result<&mut Self> {
        self.add(&turbo_stream::update(target, html, morph))
    }

    /// `remove($target)`.
    ///
    /// # Errors
    ///
    /// `setContent()`'s.
    pub fn remove(&mut self, target: &str) -> Result<&mut Self> {
        self.add(&turbo_stream::remove(target))
    }

    /// `before($target, $html)`.
    ///
    /// # Errors
    ///
    /// `setContent()`'s.
    pub fn before(&mut self, target: &str, html: &str) -> Result<&mut Self> {
        self.add(&turbo_stream::before(target, html))
    }

    /// `after($target, $html)`.
    ///
    /// # Errors
    ///
    /// `setContent()`'s.
    pub fn after(&mut self, target: &str, html: &str) -> Result<&mut Self> {
        self.add(&turbo_stream::after(target, html))
    }

    /// `refresh($requestId)`.
    ///
    /// # Errors
    ///
    /// `setContent()`'s.
    pub fn refresh(&mut self, request_id: Option<&str>) -> Result<&mut Self> {
        self.add(&turbo_stream::refresh(request_id))
    }

    /// Custom action and attributes (`action($action, $target, $html,
    /// $attr)`).
    ///
    /// # Errors
    ///
    /// [`turbo_stream::action`]'s and `setContent()`'s.
    pub fn action(
        &mut self,
        action: &str,
        target: &str,
        html: &str,
        attr: &PhpArray,
    ) -> Result<&mut Self> {
        let stream = turbo_stream::action(action, target, html, attr)?;
        self.add(&stream)
    }
}

impl Deref for TurboStreamResponse {
    type Target = Response;

    fn deref(&self) -> &Response {
        &self.0
    }
}

impl DerefMut for TurboStreamResponse {
    fn deref_mut(&mut self) -> &mut Response {
        &mut self.0
    }
}
