//! `SecurityTwigStubExtension`: stubs the Security/CSRF Twig functions
//! used by the `common` kit recipes, so the components can be rendered by
//! the functional snapshot tests without registering the whole
//! `SecurityBundle` (and a firewall) in the test kernel.
//!
//! Upstream: symfony/ux-toolkit tests/Fixtures/SecurityTwigStubExtension.php

use php_value::{PhpString, Value};
use twig::TwigCallable;
use twig::extension::Extension;
use twig::runtime::{Call, R};

pub use super::security_twig_stub_callables::functions;

/// `SecurityTwigStubExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Toolkit\\Tests\\Fixtures\\SecurityTwigStubExtension";

/// `final class SecurityTwigStubExtension extends AbstractExtension`.
pub struct SecurityTwigStubExtension;

impl Extension for SecurityTwigStubExtension {
    fn name(&self) -> &'static str {
        CLASS
    }

    fn functions(&self) -> Vec<TwigCallable> {
        functions()
    }
}

/// `?string $key`: `null`, or the string.
fn key(arguments: &[Value]) -> Option<Vec<u8>> {
    match arguments.first() {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .to_php_string()
                .map_or_else(Vec::new, |s| s.as_bytes().to_vec()),
        ),
    }
}

/// `static fn (?string $key = null): string => '/logout'.(null !== $key ? '?firewall='.$key : '')`.
#[expect(
    clippy::unnecessary_wraps,
    clippy::needless_pass_by_value,
    reason = "a Twig function takes its arguments and returns a result"
)]
pub fn logout_path(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let mut path = b"/logout".to_vec();
    if let Some(key) = key(&arguments) {
        path.extend_from_slice(b"?firewall=");
        path.extend_from_slice(&key);
    }
    Ok(Value::String(PhpString::from(path)))
}

/// `static fn (?string $key = null): string => 'http://localhost/logout'.(...)`.
#[expect(
    clippy::unnecessary_wraps,
    clippy::needless_pass_by_value,
    reason = "a Twig function takes its arguments and returns a result"
)]
#[cfg_attr(test, expect(dead_code, reason = "no kit template calls logout_url()"))]
pub fn logout_url(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let mut url = b"http://localhost/logout".to_vec();
    if let Some(key) = key(&arguments) {
        url.extend_from_slice(b"?firewall=");
        url.extend_from_slice(&key);
    }
    Ok(Value::String(PhpString::from(url)))
}

/// `static fn (string $tokenId): string => 'csrf-token-for-'.$tokenId`.
#[expect(
    clippy::unnecessary_wraps,
    clippy::needless_pass_by_value,
    reason = "a Twig function takes its arguments and returns a result"
)]
pub fn csrf_token(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let mut token = b"csrf-token-for-".to_vec();
    if let Some(id) = arguments.first().and_then(Value::to_php_string) {
        token.extend_from_slice(id.as_bytes());
    }
    Ok(Value::String(PhpString::from(token)))
}
