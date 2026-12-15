//! `CloudflareProvider`: image URLs of Cloudflare Images.
//!
//! Upstream: symfony/ux-cloudflare-image src/CloudflareProvider.php

use std::any::Any;

use php_value::url::{QueryEncoding, http_build_query_with};
use php_value::{PhpArray, Value};
use symfony_ux_image::provider::{PathEncoder, ProviderInterface};
use symfony_ux_image::{Error, Fit, ImageTransformation};

/// `final class CloudflareProvider`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudflareProvider {
    host: String,
}

impl CloudflareProvider {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Bridge\\Cloudflare\\CloudflareProvider";

    /// `new CloudflareProvider($host)`.
    pub fn new(host: impl Into<String>) -> Self {
        Self { host: host.into() }
    }
}

/// `is_bool($v) ? ($v ? 'true' : 'false') : (string) $v`.
fn option_string(value: &Value) -> Value {
    match value {
        Value::Bool(true) => Value::from("true"),
        Value::Bool(false) => Value::from("false"),
        other => other
            .to_php_string()
            .map_or_else(|| other.clone(), Value::String),
    }
}

impl ProviderInterface for CloudflareProvider {
    fn get_name(&self) -> String {
        "cloudflare".to_owned()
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

        let path = PathEncoder::encode(&transformation.path);

        // An empty "/cdn-cgi/image//" segment isn't a URL Cloudflare serves, so skip it entirely and return the origin URL.
        if options.is_empty() {
            return Ok(format!("https://{}/{path}", self.host));
        }

        // PHP_QUERY_RFC3986 encodes each key/value: a raw "#", "/", "?" or space would otherwise end or escape this comma-joined segment.
        // Cloudflare expects the literal "true"/"false", which neither (string) nor http_build_query() produce for a boolean.
        let mut strings = PhpArray::new();
        for (key, value) in options.iter() {
            strings.insert(key.clone(), option_string(value));
        }
        let encoded =
            http_build_query_with(&strings, b",", QueryEncoding::Rfc3986).unwrap_or_default();

        Ok(format!(
            "https://{}/cdn-cgi/image/{}/{path}",
            self.host,
            String::from_utf8_lossy(&encoded)
        ))
    }

    fn get_supported_operations(&self) -> Vec<String> {
        [
            "gravity",
            "dpr",
            "rotate",
            "trim",
            "blur",
            "brightness",
            "contrast",
            "gamma",
            "saturation",
            "sharpen",
            "background",
            "border",
            "anim",
            "metadata",
            "onerror",
            "compression",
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
