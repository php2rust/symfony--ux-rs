//! `KeyCdnProvider`: image URLs of `KeyCDN`'s image processing.
//!
//! Upstream: symfony/ux-keycdn-image src/KeyCdnProvider.php

use std::any::Any;
use std::fmt;

use md5::{Digest, Md5};
use php_value::url::http_build_query;
use php_value::{PhpArray, Value, base64};
use symfony_ux_image::provider::{PathEncoder, ProviderInterface};
use symfony_ux_image::{Error, Fit, ImageTransformation};

/// `final class KeyCdnProvider`.
#[derive(Clone, PartialEq, Eq)]
pub struct KeyCdnProvider {
    host: String,
    secure_token: Option<String>,
}

/// The secure token is a `#[\SensitiveParameter]`: debug output leaves it
/// out.
impl fmt::Debug for KeyCdnProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyCdnProvider")
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

impl KeyCdnProvider {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Bridge\\KeyCdn\\KeyCdnProvider";

    /// `new KeyCdnProvider($host, $secureToken)`.
    pub fn new(host: impl Into<String>, secure_token: Option<String>) -> Self {
        Self {
            host: host.into(),
            secure_token,
        }
    }

    /// `sign()`: signs an image processing request, as a zone with the
    /// "Secure Token" setting requires.
    ///
    /// The hash covers the path and the query string exactly as they
    /// appear in the URL, and the token is appended after them. See
    /// <https://www.keycdn.com/support/secure-token#secure-token-for-image-processing>.
    fn sign(secure_token: &str, path: &str, query: &str) -> String {
        let mut hasher = Md5::new();
        hasher.update(path.as_bytes());
        hasher.update(query.as_bytes());
        hasher.update(secure_token.as_bytes());
        base64::encode(&hasher.finalize())
            .replace('+', "-")
            .replace('/', "_")
            .trim_end_matches('=')
            .to_owned()
    }
}

impl ProviderInterface for KeyCdnProvider {
    fn get_name(&self) -> String {
        "keycdn".to_owned()
    }

    fn generate_url(&self, transformation: &ImageTransformation) -> Result<String, Error> {
        let mut options = PhpArray::new();
        if let Some(width) = transformation.width {
            options.insert("width", Value::Int(width));
        }
        if let Some(height) = transformation.height {
            options.insert("height", Value::Int(height));
        }
        if let Some(fit) = transformation.fit {
            let fit = match fit {
                Fit::Cover => "cover",
                Fit::Contain => "contain",
            };
            options.insert("fit", Value::from(fit));
        }
        if let Some(format) = &transformation.format {
            options.insert("format", Value::from(format.as_str()));
        }
        if let Some(quality) = transformation.quality {
            options.insert("quality", Value::Int(quality));
        }

        options.union(&transformation.operations);

        let path = format!("/{}", PathEncoder::encode(&transformation.path));
        let query = http_build_query(&options, b"&").unwrap_or_default();
        let mut query = String::from_utf8_lossy(&query).into_owned();

        if let Some(secure_token) = &self.secure_token {
            let token = Self::sign(secure_token, &path, &query);
            if !query.is_empty() {
                query.push('&');
            }
            query.push_str("token=");
            query.push_str(&token);
        }

        let query = if query.is_empty() {
            String::new()
        } else {
            format!("?{query}")
        };
        Ok(format!("https://{}{path}{query}", self.host))
    }

    fn get_supported_operations(&self) -> Vec<String> {
        [
            "position",
            "enlarge",
            "trim",
            "crop",
            "bg",
            "rotate",
            "flip",
            "flop",
            "sharpen",
            "blur",
            "gamma",
            "grayscale",
            "progressive",
            "lossless",
            "metadata",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn get_supported_formats(&self) -> Vec<String> {
        ["webp", "jpeg", "png"].map(str::to_owned).to_vec()
    }

    fn supports_auto_format(&self) -> bool {
        false
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
