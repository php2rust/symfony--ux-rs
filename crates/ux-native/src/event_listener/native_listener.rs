//! Port of `Symfony\UX\Native\EventListener\NativeListener`: tells the
//! requests of the native apps (a `User-Agent` with `Hotwire Native`)
//! apart, in the request's `_ux_is_native` attribute.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/EventListener/NativeListener.php

use php_value::Value;
use symfony_http_kernel::event::RequestEvent;

/// `NativeListener::class`.
pub const CLASS: &str = "Symfony\\UX\\Native\\EventListener\\NativeListener";

/// `NativeListener::NATIVE_ATTRIBUTE`.
pub const NATIVE_ATTRIBUTE: &str = "_ux_is_native";

/// `final class NativeListener`.
#[derive(Debug, Default, Clone, Copy)]
pub struct NativeListener;

impl NativeListener {
    /// `onKernelRequest($event)`.
    #[expect(clippy::unused_self, reason = "PHP's instance method of the listener")]
    pub fn on_kernel_request(self, event: &RequestEvent) {
        event.get_request().with_mut(|request| {
            let user_agent = request
                .headers()
                .get("User-Agent", Some(""))
                .unwrap_or_default();
            let is_native = user_agent
                .as_bytes()
                .windows(b"Hotwire Native".len())
                .any(|window| window == b"Hotwire Native");
            request
                .attributes_mut()
                .set(NATIVE_ATTRIBUTE, Value::Bool(is_native));
        });
    }
}
