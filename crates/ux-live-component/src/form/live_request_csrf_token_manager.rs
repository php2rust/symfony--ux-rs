//! Port of `Symfony\UX\LiveComponent\Form\LiveRequestCsrfTokenManager`
//! (internal): accepts the stateless form CSRF token during a live
//! component request.
//!
//! The live component endpoints are already protected against CSRF by
//! requiring the `X-Requested-With` header, while the stateless CSRF
//! protection cannot be met there: live requests never double-submit a
//! token. Session tokens are still validated by the decorated manager, as
//! is every token outside a live request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Form/LiveRequestCsrfTokenManager.php

use php_value::Value;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_security_csrf::{
    CsrfToken, CsrfTokenManagerInterface, CsrfTokenManagerRef, Error as CsrfError,
};

use crate::event_listener::live_component_subscriber::LIVE_REQUEST_ATTRIBUTE;
use crate::live_component_hydrator::hash_equals;

/// The class.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\Form\\LiveRequestCsrfTokenManager";

/// `final class LiveRequestCsrfTokenManager`.
#[derive(Debug)]
pub struct LiveRequestCsrfTokenManager {
    decorated: CsrfTokenManagerRef,
    request_stack: RequestStack,
}

impl LiveRequestCsrfTokenManager {
    /// `new LiveRequestCsrfTokenManager($decorated, $requestStack)`.
    #[must_use]
    pub const fn new(decorated: CsrfTokenManagerRef, request_stack: RequestStack) -> Self {
        Self {
            decorated,
            request_stack,
        }
    }
}

impl CsrfTokenManagerInterface for LiveRequestCsrfTokenManager {
    fn get_token(&self, token_id: &str) -> Result<CsrfToken, CsrfError> {
        self.decorated.get_token(token_id)
    }

    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, CsrfError> {
        self.decorated.refresh_token(token_id)
    }

    fn remove_token(&self, token_id: &str) -> Result<Option<String>, CsrfError> {
        self.decorated.remove_token(token_id)
    }

    fn is_token_valid(&self, token: &CsrfToken) -> Result<bool, CsrfError> {
        let live_request = self
            .request_stack
            .get_main_request()
            .is_some_and(|request| {
                request
                    .with(|r| r.attributes().get(LIVE_REQUEST_ATTRIBUTE, Value::Null))
                    .is_truthy()
            });
        if !live_request {
            return self.decorated.is_token_valid(token);
        }

        // getToken() returns a fixed value for a stateless token, and a
        // value randomized on each call for a session token
        let rendered_token = self.decorated.get_token(token.get_id())?;

        Ok(hash_equals(
            rendered_token.get_value().as_bytes(),
            token.get_value().as_bytes(),
        ) || self.decorated.is_token_valid(token)?)
    }

    fn class(&self) -> &'static str {
        CLASS
    }
}
