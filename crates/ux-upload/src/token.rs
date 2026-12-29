//! The `Symfony\UX\Upload\Token` namespace, and what the three kinds of
//! signed token have in common.
//!
//! Upstream: none

pub mod resume_token_handler;
pub mod upload_token_handler;

use php_value::url::http_build_query;
use php_value::vars::parse_str;
use php_value::{PhpArray, Value};
pub use resume_token_handler::ResumeTokenHandler;
use symfony_http_foundation::uri_signer::{Expiration, UriSigner};
pub use upload_token_handler::UploadTokenHandler;

use crate::exception::Result;
use crate::php::get_string;

/// What a token is for. The same `uri_signer` signs all of them, so each
/// payload names its kind: a token of one kind is no token of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The limits of a form field.
    Policy,
    /// The right to continue an upload.
    Resume,
    /// A completed upload.
    Upload,
}

impl Kind {
    /// The value of `k` in the payload.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Policy => "p",
            Self::Resume => "r",
            Self::Upload => "u",
        }
    }

    /// Whether `payload` is of this kind.
    pub(crate) fn is_kind_of(self, payload: &PhpArray) -> bool {
        get_string(payload, "k").is_some_and(|kind| kind.as_bytes() == self.as_str().as_bytes())
    }
}

/// The signed query string of `payload`.
pub(crate) fn sign(signer: &UriSigner, payload: &PhpArray, expires_at: i64) -> Result<String> {
    // The payloads hold no objects, the only values without a query string.
    let mut uri = b"?".to_vec();
    uri.extend(http_build_query(payload, b"&").unwrap_or_default());
    let uri = signer.sign(&uri, Some(&Expiration::Timestamp(expires_at)), None)?;
    Ok(String::from_utf8_lossy(&uri.as_bytes()[1..]).into_owned())
}

/// The payload of a token with a valid signature.
pub(crate) fn check(
    signer: &UriSigner,
    token: &[u8],
    max_length: usize,
) -> Result<Option<PhpArray>> {
    if token.is_empty() || token.len() > max_length {
        return Ok(None);
    }
    if !signer.check(&[b"?", token].concat(), None)? {
        return Ok(None);
    }
    let payload = parse_str(token);
    // UriSigner checks its own reading of the token, which differs from
    // parse_str() on control characters.
    let same = http_build_query(&payload, b"&").is_some_and(|query| query == token);
    Ok(same.then_some(payload))
}

/// `$payload[$key]` as text, for a value that is not `''`.
pub(crate) fn nullable_string(payload: &PhpArray, key: &str) -> Option<String> {
    get_string(payload, key)
        .filter(|value| !value.is_empty())
        .and_then(|value| value.to_str())
        .map(ToOwned::to_owned)
}

/// Whether all keys are strings and all values are strings.
pub(crate) fn is_string_map(payload: &PhpArray) -> bool {
    payload.iter().all(|(key, value)| {
        matches!(key, php_value::Key::Str(_)) && matches!(value, Value::String(_))
    })
}
