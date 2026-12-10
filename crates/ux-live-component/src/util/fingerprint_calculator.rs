//! Port of `Symfony\UX\LiveComponent\Util\FingerprintCalculator`: the
//! fingerprint of the props a child component got from its parent, so
//! that a re-render knows whether they changed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Util/FingerprintCalculator.php

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use php_value::serialize::serialize;
use php_value::{PhpArray, Thrown, Value};
use sha2::Sha256;

use crate::metadata::live_component_metadata::LiveComponentMetadata;

/// `final class FingerprintCalculator`.
pub struct FingerprintCalculator {
    /// `#[\SensitiveParameter] $secret`.
    secret: Vec<u8>,
}

impl fmt::Debug for FingerprintCalculator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // the secret is a sensitive parameter
        f.write_str("FingerprintCalculator")
    }
}

impl FingerprintCalculator {
    /// `new FingerprintCalculator($secret)`.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for an empty (falsy) secret.
    pub fn new(secret: &[u8]) -> Result<Self, Thrown> {
        if secret.is_empty() || secret == b"0" {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "A non-empty secret is required.",
                0,
            ));
        }
        Ok(Self {
            secret: secret.to_vec(),
        })
    }

    /// `calculateFingerprint($inputProps, $liveMetadata)`: `''` when no
    /// prop accepts updates from the parent, else
    /// `base64_encode(hash_hmac('sha256', serialize($props), $secret, true))`.
    #[must_use]
    pub fn calculate_fingerprint(
        &self,
        input_props: &PhpArray,
        live_metadata: &LiveComponentMetadata,
    ) -> String {
        let fingerprint_props =
            live_metadata.get_only_props_that_accept_updates_from_parent(input_props);
        if fingerprint_props.is_empty() {
            return String::new();
        }

        let serialized = serialize(&Value::Array(fingerprint_props));
        // HMAC takes a key of any length
        let Ok(mut mac) = <Hmac<Sha256> as KeyInit>::new_from_slice(&self.secret) else {
            return String::new();
        };
        mac.update(serialized.as_bytes());
        STANDARD.encode(mac.finalize().into_bytes())
    }
}
