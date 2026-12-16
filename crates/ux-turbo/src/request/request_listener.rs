//! Port of `Symfony\UX\Turbo\Request\RequestListener`: registers the
//! Turbo Stream format on each request (`kernel.request`, priority 256).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Request/RequestListener.php

use symfony_http_foundation::request::Request;

pub use crate::classes::REQUEST_LISTENER as CLASS;
use crate::turbo_bundle::{STREAM_FORMAT, STREAM_MEDIA_TYPE};

/// `final class RequestListener`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RequestListener;

impl RequestListener {
    /// `__invoke()`: `(new Request())->setFormat(TurboBundle::STREAM_FORMAT,
    /// TurboBundle::STREAM_MEDIA_TYPE)`.
    #[expect(
        clippy::unused_self,
        reason = "PHP's `__invoke()` of the listener service"
    )]
    pub fn invoke(self) {
        Request::default().set_format(STREAM_FORMAT, [STREAM_MEDIA_TYPE]);
    }
}
