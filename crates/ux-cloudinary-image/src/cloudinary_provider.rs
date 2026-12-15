//! `CloudinaryProvider`: image URLs of Cloudinary, from its media library
//! (upload delivery) or from an origin (fetch delivery).
//!
//! Upstream: symfony/ux-cloudinary-image src/CloudinaryProvider.php

use std::any::Any;
use std::fmt;

use php_value::url::rawurlencode;
use php_value::{PhpArray, Value, base64};
use sha1::{Digest, Sha1};
use symfony_ux_image::provider::{PathEncoder, ProviderInterface};
use symfony_ux_image::{Error, Fit, ImageTransformation};

/// `final class CloudinaryProvider`.
#[derive(Clone, PartialEq, Eq)]
pub struct CloudinaryProvider {
    cloud_name: String,
    origin: Option<String>,
    api_secret: Option<String>,
}

/// The API secret is a `#[\SensitiveParameter]`: debug output leaves it
/// out.
impl fmt::Debug for CloudinaryProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CloudinaryProvider")
            .field("cloud_name", &self.cloud_name)
            .field("origin", &self.origin)
            .finish_non_exhaustive()
    }
}

/// `(string) $value`.
fn string_of(value: &Value) -> String {
    value.to_php_string().map_or_else(String::new, |string| {
        String::from_utf8_lossy(string.as_bytes()).into_owned()
    })
}

impl CloudinaryProvider {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Bridge\\Cloudinary\\CloudinaryProvider";

    /// `new CloudinaryProvider($cloudName, $origin, $apiSecret)`: `origin`
    /// is the base URL Cloudinary fetches the originals from; `None`
    /// delivers them from the media library, by public ID.
    pub fn new(
        cloud_name: impl Into<String>,
        origin: Option<&str>,
        api_secret: Option<String>,
    ) -> Self {
        Self {
            cloud_name: cloud_name.into(),
            origin: origin.map(|origin| origin.trim_end_matches('/').to_owned()),
            api_secret,
        }
    }

    /// `encodeValue()`.
    fn encode_value(name: &str, value: &str) -> Result<String, Error> {
        // Cloudinary decodes the URL before parsing the transformation, so an escaped "/" or "," would still split it.
        let lower = value.to_ascii_lowercase();
        if ["/", ",", "%2f", "%2c"]
            .iter()
            .any(|needle| lower.contains(needle))
        {
            return Err(Error::invalid_argument(format!(
                "The value \"{value}\" of the \"{name}\" Cloudinary operation must not contain a \"/\" or a \",\"."
            )));
        }

        Ok(String::from_utf8_lossy(&rawurlencode(value.as_bytes())).replace("%3A", ":"))
    }

    /// `sign()`: see
    /// <https://cloudinary.com/documentation/control_access_to_media#signed_delivery_urls>.
    fn sign(api_secret: &str, transformation: &str, source: &str) -> String {
        let to_sign = format!("{transformation}/{source}");
        let mut hasher = Sha1::new();
        hasher.update(to_sign.trim_start_matches('/').as_bytes());
        hasher.update(api_secret.as_bytes());
        let signature = base64::encode(&hasher.finalize())
            .replace('+', "-")
            .replace('/', "_");

        format!("s--{}--", signature.get(..8).unwrap_or(&signature))
    }
}

impl ProviderInterface for CloudinaryProvider {
    fn get_name(&self) -> String {
        "cloudinary".to_owned()
    }

    fn generate_url(&self, transformation: &ImageTransformation) -> Result<String, Error> {
        let mut parameters = PhpArray::new();
        if let Some(width) = transformation.width {
            parameters.insert("w", Value::Int(width));
        }
        if let Some(height) = transformation.height {
            parameters.insert("h", Value::Int(height));
        }
        if let Some(fit) = transformation.fit {
            let fit = match fit {
                Fit::Cover => "fill",
                Fit::Contain => "fit",
            };
            parameters.insert("c", Value::from(fit));
        }
        match transformation.format.as_deref() {
            None => {}
            Some("jpeg") => parameters.insert("f", Value::from("jpg")),
            Some(format) => parameters.insert("f", Value::from(format)),
        }
        if let Some(quality) = transformation.quality {
            parameters.insert("q", Value::Int(quality));
        }

        parameters.union(&transformation.operations);

        let mut components = Vec::new();
        for (name, value) in parameters.iter() {
            let name = string_of(&name.to_value());
            let encoded = Self::encode_value(&name, &string_of(value))?;
            components.push(format!("{name}_{encoded}"));
        }

        let transformation_string = components.join(",");
        let prefix = self
            .origin
            .as_ref()
            .map_or_else(String::new, |origin| format!("{origin}/"));
        let mut path = format!(
            "{transformation_string}/{prefix}{}",
            PathEncoder::encode(&transformation.path)
        )
        .trim_start_matches('/')
        .to_owned();

        if let Some(api_secret) = &self.api_secret {
            let source = format!("{prefix}{}", transformation.path.trim_start_matches('/'));
            path = format!(
                "{}/{path}",
                Self::sign(api_secret, &transformation_string, &source)
            );
        }

        Ok(format!(
            "https://res.cloudinary.com/{}/image/{}/{path}",
            String::from_utf8_lossy(&rawurlencode(self.cloud_name.as_bytes())),
            if self.origin.is_none() {
                "upload"
            } else {
                "fetch"
            }
        ))
    }

    fn get_supported_operations(&self) -> Vec<String> {
        [
            "a", "b", "bo", "co", "d", "dpr", "e", "fl", "g", "o", "r", "t", "x", "y", "z",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn get_supported_formats(&self) -> Vec<String> {
        ["avif", "webp", "jpeg", "png"].map(str::to_owned).to_vec()
    }

    fn supports_auto_format(&self) -> bool {
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
