//! Port of `Symfony\UX\Native\Navigation\NativeNavigator`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/Navigation/NativeNavigator.php

use std::fmt;

use php_value::{PhpArray, PhpString, Value};
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request_stack::RequestStack;

use super::HistoricalLocation;
use crate::error::Error;
use crate::event_listener::native_listener::NATIVE_ATTRIBUTE;

/// `NativeNavigator::class`.
pub const CLASS: &str = "Symfony\\UX\\Native\\Navigation\\NativeNavigator";

/// `Response::HTTP_SEE_OTHER`.
const HTTP_SEE_OTHER: i64 = 303;

/// `UrlGeneratorInterface::generate($name, $parameters)`.
pub type GenerateUrl = Box<dyn Fn(&str, PhpArray) -> Result<String, Error> + Send + Sync>;

/// `final class NativeNavigator`: redirects Hotwire Native apps to a
/// historical location, and browsers to a regular page.
///
/// Every redirection uses the 303 status code, so the next request is a
/// GET, as Turbo expects after a form submission.
pub struct NativeNavigator {
    request_stack: RequestStack,
    generate_url: GenerateUrl,
}

impl fmt::Debug for NativeNavigator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NativeNavigator")
            .field("request_stack", &self.request_stack)
            .finish_non_exhaustive()
    }
}

/// `new RedirectResponse($url, Response::HTTP_SEE_OTHER)`.
fn see_other(url: impl Into<PhpString>) -> Result<RedirectResponse, Error> {
    let headers: [(&str, &str); 0] = [];
    Ok(RedirectResponse::new(url, HTTP_SEE_OTHER, headers)?)
}

impl NativeNavigator {
    /// `new NativeNavigator($requestStack, $urlGenerator)`.
    #[must_use]
    pub const fn new(request_stack: RequestStack, generate_url: GenerateUrl) -> Self {
        Self {
            request_stack,
            generate_url,
        }
    }

    /// `isNative()`.
    #[must_use]
    pub fn is_native(&self) -> bool {
        self.request_stack
            .get_current_request()
            .is_some_and(|request| {
                request.with(|request| {
                    request.attributes().get(NATIVE_ATTRIBUTE, Value::Null) == Value::Bool(true)
                })
            })
    }

    /// `redirect($location)`: redirects to the historical location, which
    /// only a Hotwire Native app knows how to handle.
    ///
    /// # Errors
    ///
    /// `LogicException` when the current request does not come from a
    /// Hotwire Native app.
    pub fn redirect(&self, location: HistoricalLocation) -> Result<RedirectResponse, Error> {
        if !self.is_native() {
            return Err(Error::new(
                "LogicException",
                format!(
                    "Cannot redirect to the \"{}\" historical location: the current request does not come from a Hotwire Native app. Use \"{CLASS}::redirectOr()\" to redirect browsers to a regular page.",
                    location.value()
                ),
            ));
        }

        self.redirect_to_historical_location(location)
    }

    /// `redirectOr($location, $url)`: redirects a Hotwire Native app to
    /// the historical location, and a browser to the given URL.
    ///
    /// # Errors
    ///
    /// What the URL generator throws, and `InvalidArgumentException` for
    /// an empty URL.
    pub fn redirect_or(
        &self,
        location: HistoricalLocation,
        url: &str,
    ) -> Result<RedirectResponse, Error> {
        if self.is_native() {
            return self.redirect_to_historical_location(location);
        }

        see_other(url)
    }

    /// `redirectOrToRoute($location, $route, $parameters)`: redirects a
    /// Hotwire Native app to the historical location, and a browser to the
    /// given route.
    ///
    /// # Errors
    ///
    /// What the URL generator throws.
    pub fn redirect_or_to_route(
        &self,
        location: HistoricalLocation,
        route: &str,
        parameters: PhpArray,
    ) -> Result<RedirectResponse, Error> {
        if self.is_native() {
            return self.redirect_to_historical_location(location);
        }

        see_other((self.generate_url)(route, parameters)?)
    }

    /// `redirectOrBackOr($location, $fallbackUrl)`: redirects a Hotwire
    /// Native app to the historical location, and a browser back to the
    /// previous page.
    ///
    /// The browser goes back only when the Referer header comes from the
    /// same origin, otherwise it goes to the fallback URL.
    ///
    /// # Errors
    ///
    /// What the URL generator throws, `SuspiciousOperationException` for
    /// an untrusted host, and `InvalidArgumentException` for an empty URL.
    pub fn redirect_or_back_or(
        &self,
        location: HistoricalLocation,
        fallback_url: &str,
    ) -> Result<RedirectResponse, Error> {
        if self.is_native() {
            return self.redirect_to_historical_location(location);
        }

        self.same_origin_referer()?
            .map_or_else(|| see_other(fallback_url), see_other)
    }

    /// The Referer header, when it comes from the origin of the request.
    fn same_origin_referer(&self) -> Result<Option<Vec<u8>>, Error> {
        let Some(request) = self.request_stack.get_current_request() else {
            return Ok(None);
        };

        request.with_mut(|request| {
            let Some(referer) = request
                .headers()
                .get("Referer", None)
                .map(|referer| referer.as_bytes().to_vec())
            else {
                return Ok(None);
            };
            let origin = request.get_scheme_and_http_host()?;

            // str_starts_with($referer.'/', $origin.'/')
            let is_same_origin = referer
                .strip_prefix(origin.as_bytes())
                .is_some_and(|rest| matches!(rest.first(), None | Some(b'/')));
            Ok(is_same_origin.then_some(referer))
        })
    }

    /// `redirectToHistoricalLocation($location)`.
    fn redirect_to_historical_location(
        &self,
        location: HistoricalLocation,
    ) -> Result<RedirectResponse, Error> {
        let route = format!("ux_native_{}_historical_location", location.value());

        see_other((self.generate_url)(&route, PhpArray::new())?)
    }
}
