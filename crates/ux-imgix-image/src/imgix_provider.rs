//! `ImgixProvider`: image URLs of imgix.
//!
//! Upstream: symfony/ux-imgix-image src/ImgixProvider.php

use std::any::Any;
use std::fmt;

use md5::{Digest, Md5};
use php_value::url::{QueryEncoding, bin2hex, http_build_query_with};
use php_value::{Key, PhpArray, Value};
use symfony_ux_image::provider::{PathEncoder, ProviderInterface};
use symfony_ux_image::{Error, Fit, ImageTransformation};

/// `final class ImgixProvider`.
#[derive(Clone, PartialEq, Eq)]
pub struct ImgixProvider {
    host: String,
    sign_key: Option<String>,
}

/// The sign key is a `#[\SensitiveParameter]`: debug output leaves it out.
impl fmt::Debug for ImgixProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImgixProvider")
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

impl ImgixProvider {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Bridge\\Imgix\\ImgixProvider";

    /// `new ImgixProvider($host, $signKey)`.
    pub fn new(host: impl Into<String>, sign_key: Option<String>) -> Self {
        Self {
            host: host.into(),
            sign_key,
        }
    }

    /// `sign()`: see
    /// <https://docs.imgix.com/en-US/getting-started/setup/securing-assets>.
    fn sign(sign_key: &str, path: &str, query: &str) -> String {
        let mut hasher = Md5::new();
        hasher.update(sign_key.as_bytes());
        hasher.update(path.as_bytes());
        if !query.is_empty() {
            hasher.update(b"?");
            hasher.update(query.as_bytes());
        }
        String::from_utf8_lossy(&bin2hex(&hasher.finalize())).into_owned()
    }
}

impl ProviderInterface for ImgixProvider {
    fn get_name(&self) -> String {
        "imgix".to_owned()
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
                Fit::Cover => "crop",
                Fit::Contain => "clip",
            };
            parameters.insert("fit", Value::from(fit));
        }
        match transformation.format.as_deref() {
            None | Some("auto") => {}
            Some("jpeg") => parameters.insert("fm", Value::from("jpg")),
            Some(format) => parameters.insert("fm", Value::from(format)),
        }
        if let Some(quality) = transformation.quality {
            parameters.insert("q", Value::Int(quality));
        }

        parameters.union(&transformation.operations);

        // imgix negotiates the format through "auto", which also takes the "compress" and "enhance" flags
        if transformation.format.as_deref() == Some("auto") {
            let key = Key::from("auto");
            let auto = match parameters.get(&key) {
                None | Some(Value::Null) => "format".to_owned(),
                Some(existing) => {
                    let existing = existing.to_php_string().unwrap_or_default();
                    format!("format,{}", String::from_utf8_lossy(existing.as_bytes()))
                }
            };
            parameters.insert(key, Value::from(auto));
        }

        let path = format!("/{}", PathEncoder::encode(&transformation.path));
        let query =
            http_build_query_with(&parameters, b"&", QueryEncoding::Rfc3986).unwrap_or_default();
        let mut query = String::from_utf8_lossy(&query).into_owned();

        if let Some(sign_key) = &self.sign_key {
            let signature = Self::sign(sign_key, &path, &query);
            if !query.is_empty() {
                query.push('&');
            }
            query.push_str("s=");
            query.push_str(&signature);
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
            "auto",
            "bg",
            "blur",
            "border",
            "bri",
            "con",
            "crop",
            "dpr",
            "exp",
            "fill",
            "fill-color",
            "flip",
            "fp-x",
            "fp-y",
            "fp-z",
            "gam",
            "high",
            "invert",
            "monochrome",
            "orient",
            "pad",
            "rect",
            "rot",
            "sat",
            "sepia",
            "shad",
            "sharp",
            "trim",
            "usm",
            "vib",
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
