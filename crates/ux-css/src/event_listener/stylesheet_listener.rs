//! Port of `Symfony\UX\Css\EventListener\StylesheetListener` (internal): in
//! debug, brings the stylesheet up to date before the page renders and
//! links to it.
//!
//! Upstream: symfony/ux-css src/EventListener/StylesheetListener.php

#![expect(
    clippy::disallowed_types,
    reason = "the listener shares the dumper, as in PHP"
)]

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, Throwable, UndefinedMethod,
};
use symfony_http_foundation::request::Request;
use symfony_http_kernel::event::RequestEvent;

use crate::dumper::stylesheet_dumper::StylesheetDumper;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Css\\EventListener\\StylesheetListener";

/// `StylesheetListener`.
#[derive(Debug)]
pub struct StylesheetListener {
    dumper: Arc<StylesheetDumper>,
}

impl StylesheetListener {
    /// `new StylesheetListener($dumper)`.
    #[must_use]
    pub const fn new(dumper: Arc<StylesheetDumper>) -> Self {
        Self { dumper }
    }

    /// `__invoke()`.
    pub fn invoke(&self, event: &RequestEvent) -> Result<(), Throwable> {
        if !event.is_main_request() {
            return Ok(());
        }
        let path = event.get_request().with_mut(Request::get_path_info)?;
        let path = path.as_bytes();
        if path.starts_with(b"/_wdt") || path.starts_with(b"/_profiler") {
            return Ok(());
        }
        self.dumper
            .update()
            .map(|_| ())
            .map_err(|e| Throwable::from(Box::new(e)))
    }
}

impl Callable for StylesheetListener {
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
        if !method.eq_ignore_ascii_case("__invoke") {
            return Err(UndefinedMethod::error(CLASS, method));
        }
        let given = event.class().to_owned();
        let event = event.downcast_mut::<RequestEvent>().ok_or_else(|| {
            Throwable::from(format!(
                "{CLASS}::__invoke(): Argument #1 ($event) must be of type {}, {given} given",
                RequestEvent::CLASS
            ))
        })?;
        self.invoke(event)
    }
}
