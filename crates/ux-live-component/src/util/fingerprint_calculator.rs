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
use php_value::value::spl_object_id;
use php_value::{Object, PhpArray, Thrown, Value};
use sha2::Sha256;

use crate::hydration::HydrationExtensionInterface;
use crate::metadata::live_component_metadata::LiveComponentMetadata;

/// `final class FingerprintCalculator`.
pub struct FingerprintCalculator {
    /// `#[\SensitiveParameter] $secret`.
    secret: Vec<u8>,
    /// `$hydrationExtensions`.
    hydration_extensions: Vec<Box<dyn HydrationExtensionInterface>>,
}

/// `Doctrine\Common\Collections\Collection`.
const COLLECTION: &str = "Doctrine\\Common\\Collections\\Collection";

impl fmt::Debug for FingerprintCalculator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // the secret is a sensitive parameter
        f.write_str("FingerprintCalculator")
    }
}

impl FingerprintCalculator {
    /// `new FingerprintCalculator($secret, $hydrationExtensions)`.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for an empty (falsy) secret.
    pub fn new(
        secret: &[u8],
        hydration_extensions: Vec<Box<dyn HydrationExtensionInterface>>,
    ) -> Result<Self, Thrown> {
        if secret.is_empty() || secret == b"0" {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "A non-empty secret is required.",
                0,
            ));
        }
        Ok(Self {
            secret: secret.to_vec(),
            hydration_extensions,
        })
    }

    /// `calculateFingerprint($inputProps, $liveMetadata)`: `''` when no
    /// prop accepts updates from the parent, else
    /// `base64_encode(hash_hmac('sha256', serialize($props), $secret, true))`
    /// of the normalized props.
    ///
    /// # Errors
    ///
    /// What a hydration extension or a `__serialize()` method throws.
    pub fn calculate_fingerprint(
        &self,
        input_props: &PhpArray,
        live_metadata: &LiveComponentMetadata,
    ) -> Result<String, Thrown> {
        let fingerprint_props =
            live_metadata.get_only_props_that_accept_updates_from_parent(input_props);
        if fingerprint_props.is_empty() {
            return Ok(String::new());
        }

        let props = self.normalize(&Value::Array(fingerprint_props), &mut Vec::new())?;
        let serialized = serialize(&props);
        // HMAC takes a key of any length
        let Ok(mut mac) = <Hmac<Sha256> as KeyInit>::new_from_slice(&self.secret) else {
            return Ok(String::new());
        };
        mac.update(serialized.as_bytes());
        Ok(STANDARD.encode(mac.finalize().into_bytes()))
    }

    /// `normalize($value, $parents)`: replaces entities by their fields and
    /// by the identifier of their to-one associations.
    ///
    /// The fingerprint is sent to the browser, so it does not depend on what
    /// the entity manager has loaded, like the state of associated entities.
    fn normalize(&self, value: &Value, parents: &mut Vec<i64>) -> Result<Value, Thrown> {
        match value {
            Value::Array(array) => self.normalize_array(array, parents).map(Value::Array),
            Value::Object(object) if object.instance_of(COLLECTION) => {
                match object.call_method("toArray", &[]).transpose()? {
                    Some(Value::Array(array)) => {
                        self.normalize_array(&array, parents).map(Value::Array)
                    }
                    _ => Ok(value.clone()),
                }
            }
            Value::Object(object) if !object.instance_of("UnitEnum") => {
                self.normalize_object(object, parents)
            }
            _ => Ok(value.clone()),
        }
    }

    /// The array branch of `normalize()`.
    fn normalize_array(
        &self,
        array: &PhpArray,
        parents: &mut Vec<i64>,
    ) -> Result<PhpArray, Thrown> {
        let mut normalized = PhpArray::new();
        for (key, item) in array.iter() {
            normalized.insert(key.clone(), self.normalize(item, parents)?);
        }
        Ok(normalized)
    }

    /// The object branch of `normalize()`.
    fn normalize_object(&self, object: &Object, parents: &mut Vec<i64>) -> Result<Value, Thrown> {
        let class = object.class();
        let id = spl_object_id(object);
        if parents.contains(&id) {
            return Ok(Value::from(class));
        }

        for extension in &self.hydration_extensions {
            if !extension.supports(class) {
                continue;
            }

            let Some(data) = extension.dehydrate_for_fingerprint(object)? else {
                return extension.dehydrate(object);
            };
            parents.push(id);
            let normalized = self.normalize(&data, parents);
            parents.pop();
            return normalized;
        }

        let data = if let Some(thrown) = object.serialize_exception() {
            return Err(thrown);
        } else if let Some(data) = object.magic_serialize() {
            data
        } else if object
            .methods()
            .iter()
            .any(|method| method.eq_ignore_ascii_case("__sleep"))
        {
            return Ok(Value::Object(object.clone()));
        } else {
            // (array) $value
            object.properties()
        };

        parents.push(id);
        let normalized = self.normalize_array(&data, parents);
        parents.pop();
        Ok(Value::Array(PhpArray::list([
            Value::from(class),
            Value::Array(normalized?),
        ])))
    }
}
