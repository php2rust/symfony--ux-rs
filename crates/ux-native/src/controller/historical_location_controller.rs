//! Port of `Symfony\UX\Native\Controller\HistoricalLocationController`:
//! answers the requests to the historical locations.
//!
//! A Hotwire Native app intercepts these locations and never displays the
//! response, but a browser can still reach them, from its history or a
//! bookmark. [`declare_class`] gives the class with its methods, for the
//! http-kernel program that resolves controllers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/Controller/HistoricalLocationController.php

#![expect(
    clippy::disallowed_types,
    reason = "http-kernel throwables are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{Handle, PhpArray, PhpObject};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult};
use symfony_http_kernel::controller_resolver::{Class, Method};
use symfony_http_kernel::exception::Throwable;

use crate::error::Error;

/// `HistoricalLocationController::class`.
pub const CLASS: &str = "Symfony\\UX\\Native\\Controller\\HistoricalLocationController";

/// `final class HistoricalLocationController`.
#[derive(Debug, Default, Clone, Copy)]
pub struct HistoricalLocationController;

impl HistoricalLocationController {
    /// `recede()`.
    ///
    /// # Errors
    ///
    /// None in practice: the status code and the headers are valid.
    #[expect(
        clippy::unused_self,
        reason = "the method of a PHP object, called on it"
    )]
    pub fn recede(self) -> Result<Response, Error> {
        Self::create_response("Going back…")
    }

    /// `refresh()`.
    ///
    /// # Errors
    ///
    /// None in practice: the status code and the headers are valid.
    #[expect(
        clippy::unused_self,
        reason = "the method of a PHP object, called on it"
    )]
    pub fn refresh(self) -> Result<Response, Error> {
        Self::create_response("Refreshing…")
    }

    /// `resume()`.
    ///
    /// # Errors
    ///
    /// None in practice: the status code and the headers are valid.
    #[expect(
        clippy::unused_self,
        reason = "the method of a PHP object, called on it"
    )]
    pub fn resume(self) -> Result<Response, Error> {
        Self::create_response("Staying put…")
    }

    /// `createResponse($message)`.
    fn create_response(message: &str) -> Result<Response, Error> {
        let headers =
            ResponseHeaderBag::new([("X-Robots-Tag", "noindex"), ("Cache-Control", "no-store")])?;
        Ok(Response::new(
            Some(format!(
                "<!DOCTYPE html><html><head><meta charset=\"UTF-8\"><meta name=\"robots\" content=\"noindex\"><title>{message}</title></head><body><p>{message}</p></body></html>"
            )),
            200,
            headers,
        )?)
    }
}

/// The `ux_native.controller.historical_location` service.
impl PhpObject for HistoricalLocationController {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["recede", "refresh", "resume"].map(str::to_owned).to_vec()
    }
}

/// A public method of the controller.
fn method(
    name: &'static str,
    respond: fn(HistoricalLocationController) -> Result<Response, Error>,
) -> Method {
    let run = move || {
        respond(HistoricalLocationController)
            .map(|response| ControllerResult::Response(Handle::new(response)))
            .map_err(|e| Arc::new(e) as Throwable)
    };
    let controller = Controller::new(move |_| run()).with_name(format!("{CLASS}::{name}"));
    Method::new(name, controller).with_this(move |_, _| run())
}

/// The controller's class, for the http-kernel program.
#[must_use]
pub fn declare_class() -> Class {
    Class::new(CLASS)
        .with_method(method("recede", HistoricalLocationController::recede))
        .with_method(method("refresh", HistoricalLocationController::refresh))
        .with_method(method("resume", HistoricalLocationController::resume))
}
