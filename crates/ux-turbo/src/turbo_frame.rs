//! Port of `Symfony\UX\Turbo\TurboFrame`: whether the current request
//! comes from a Turbo Frame, and its ID.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/TurboFrame.php

use php_value::PhpString;
use symfony_http_foundation::request_stack::RequestStack;

/// `final class TurboFrame`.
#[derive(Debug, Clone)]
pub struct TurboFrame {
    request_stack: RequestStack,
}

impl TurboFrame {
    /// `TurboFrame::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\Turbo\\TurboFrame";

    /// `new TurboFrame($requestStack)`.
    #[must_use]
    pub const fn new(request_stack: RequestStack) -> Self {
        Self { request_stack }
    }

    /// Returns true if the current request was triggered by a Turbo
    /// Frame.
    ///
    /// Turbo sets the "Turbo-Frame" HTTP header when navigating inside a
    /// frame.
    #[must_use]
    pub fn is_frame_request(&self) -> bool {
        self.get_request_id().is_some()
    }

    /// Returns the ID of the Turbo Frame that triggered the current
    /// request, or `None` if the request was not triggered by a Turbo
    /// Frame.
    #[must_use]
    pub fn get_request_id(&self) -> Option<PhpString> {
        let request = self.request_stack.get_current_request()?;
        request.with(|request| request.headers().get("Turbo-Frame", None))
    }
}
