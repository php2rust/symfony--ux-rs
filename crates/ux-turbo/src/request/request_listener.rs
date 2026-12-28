//! Port of `Symfony\UX\Turbo\Request\RequestListener`: registers the
//! Turbo Stream format on each request (`kernel.request`, priority 256).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Request/RequestListener.php

use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, Throwable, UndefinedMethod,
};
use symfony_http_kernel::event::RequestEvent;

pub use crate::classes::REQUEST_LISTENER as CLASS;
use crate::turbo_bundle::{STREAM_FORMAT, STREAM_MEDIA_TYPE};

/// `final class RequestListener`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RequestListener;

impl RequestListener {
    /// `__invoke($event)`:
    /// `$event->getRequest()->setFormat(TurboBundle::STREAM_FORMAT,
    /// TurboBundle::STREAM_MEDIA_TYPE)`.
    #[expect(
        clippy::unused_self,
        reason = "the method of a PHP object, called on it"
    )]
    pub fn invoke(self, event: &RequestEvent) {
        event
            .get_request()
            .with_mut(|request| request.set_format(STREAM_FORMAT, [STREAM_MEDIA_TYPE]));
    }
}

impl Callable for RequestListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        if method.eq_ignore_ascii_case("__invoke") {
            let given = event.class().to_owned();
            let event = event.downcast_ref::<RequestEvent>().ok_or_else(|| {
                Box::new(DiError::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{CLASS}::__invoke(): Argument #1 ($event) must be of type {}, {given} given",
                        RequestEvent::CLASS
                    ),
                ))
            })?;
            self.invoke(event);
            return Ok(());
        }
        Err(UndefinedMethod::error(CLASS, method))
    }
}
