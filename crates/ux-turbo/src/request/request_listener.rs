//! Port of `Symfony\UX\Turbo\Request\RequestListener`: registers the
//! Turbo Stream format on each request (`kernel.request`, priority 256).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Request/RequestListener.php

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, Throwable, UndefinedMethod,
};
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

impl Callable for RequestListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        _event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        if method.eq_ignore_ascii_case("__invoke") {
            self.invoke();
            return Ok(());
        }
        Err(UndefinedMethod::error(CLASS, method))
    }
}
