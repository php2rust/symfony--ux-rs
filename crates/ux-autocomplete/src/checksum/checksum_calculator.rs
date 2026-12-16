//! Port of `Symfony\UX\Autocomplete\Checksum\ChecksumCalculator`: the
//! HMAC-SHA256 of the JSON of an array, its keys sorted recursively.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Checksum/ChecksumCalculator.php

use hmac::{Hmac, KeyInit as _, Mac as _};
use php_value::base64::encode as base64_encode;
use php_value::json::encode as json_encode;
use php_value::{PhpArray, Value};
use sha2::Sha256;

/// `ChecksumCalculator::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\Checksum\\ChecksumCalculator";

/// `class ChecksumCalculator`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecksumCalculator {
    secret: Vec<u8>,
}

impl ChecksumCalculator {
    /// `new ChecksumCalculator($secret)`.
    #[must_use]
    pub fn new(secret: impl Into<Vec<u8>>) -> Self {
        Self {
            secret: secret.into(),
        }
    }

    /// `calculateForArray($data)`:
    /// `base64_encode(hash_hmac('sha256', json_encode($data), $secret, true))`.
    #[must_use]
    pub fn calculate_for_array(&self, data: &PhpArray) -> String {
        let mut data = data.clone();
        sort_keys_recursively(&mut data);
        // json_encode() returns false for a value it cannot encode, and
        // hash_hmac() hashes '' then.
        let json = json_encode(&Value::Array(data), 0, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.secret)
            .unwrap_or_else(|_| unreachable!("HMAC takes a key of any length"));
        mac.update(json.as_bytes());
        base64_encode(&mac.finalize().into_bytes())
    }
}

/// `sortKeysRecursively($data)`.
fn sort_keys_recursively(data: &mut PhpArray) {
    let keys: Vec<_> = data.keys().cloned().collect();
    for key in keys {
        if let Some(Value::Array(array)) = data.get_mut(&key) {
            sort_keys_recursively(array);
        }
    }
    data.ksort();
}
