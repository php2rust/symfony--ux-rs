//! `IpxProvider`: image URLs of an IPX server.
//!
//! Upstream: symfony/ux-ipx-image src/IpxProvider.php

use std::any::Any;

use php_value::url::rawurlencode;
use php_value::{PhpArray, Value};
use symfony_ux_image::provider::{PathEncoder, ProviderInterface};
use symfony_ux_image::{Error, Fit, ImageTransformation};

/// `final class IpxProvider`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpxProvider {
    base_url: String,
}

/// `(string) $value`.
fn string_of(value: &Value) -> String {
    value.to_php_string().map_or_else(String::new, |string| {
        String::from_utf8_lossy(string.as_bytes()).into_owned()
    })
}

/// `rawurlencode()` of a string.
fn encode(value: &[u8]) -> String {
    String::from_utf8_lossy(&rawurlencode(value)).into_owned()
}

impl IpxProvider {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Bridge\\Ipx\\IpxProvider";

    /// `new IpxProvider($host, $port, $basePath, $secure)`; PHP's defaults
    /// are `None`, `""` and `true`.
    pub fn new(host: &str, port: Option<i64>, base_path: &str, secure: bool) -> Self {
        let scheme = if secure { "https" } else { "http" };
        let port = port.map_or_else(String::new, |port| format!(":{port}"));

        Self {
            base_url: format!("{scheme}://{host}{port}{}", base_path.trim_end_matches('/')),
        }
    }

    /// One modifier of the URL.
    fn modifier(name: &str, value: &Value) -> String {
        let name = encode(name.as_bytes());

        match value {
            Value::Bool(true) => name,
            Value::Bool(false) => format!("{name}_false"),
            // rawurlencode() keeps the "_" that separates arguments, and encodes the "," that separates modifiers
            value => {
                let value = value
                    .to_php_string()
                    .map_or_else(String::new, |value| encode(value.as_bytes()));
                format!("{name}_{value}")
            }
        }
    }
}

impl ProviderInterface for IpxProvider {
    fn get_name(&self) -> String {
        "ipx".to_owned()
    }

    fn generate_url(&self, transformation: &ImageTransformation) -> Result<String, Error> {
        let mut modifiers = PhpArray::new();
        // IPX applies "w" and "h" as two separate resizes, and reads "fit" only with "s"
        match (transformation.width, transformation.height) {
            (Some(width), Some(height)) => {
                modifiers.insert("s", Value::from(format!("{width}x{height}")));
            }
            (Some(width), None) => modifiers.insert("w", Value::Int(width)),
            (None, Some(height)) => modifiers.insert("h", Value::Int(height)),
            (None, None) => {}
        }
        if let Some(fit) = transformation.fit {
            let fit = match fit {
                Fit::Cover => "cover",
                // sharp's "contain" pads the image to the requested box, "inside" does not
                Fit::Contain => "inside",
            };
            modifiers.insert("fit", Value::from(fit));
        }
        if let Some(format) = &transformation.format {
            modifiers.insert("f", Value::from(format.as_str()));
        }
        if let Some(quality) = transformation.quality {
            modifiers.insert("q", Value::Int(quality));
        }

        modifiers.union(&transformation.operations);

        let parts: Vec<String> = modifiers
            .iter()
            .map(|(name, value)| Self::modifier(&string_of(&name.to_value()), value))
            .collect();
        let segment = if parts.is_empty() {
            "_".to_owned()
        } else {
            parts.join(",")
        };

        Ok(format!(
            "{}/{segment}/{}",
            self.base_url,
            PathEncoder::encode(&transformation.path)
        ))
    }

    fn get_supported_operations(&self) -> Vec<String> {
        [
            "animated",
            "autoorient",
            "background",
            "blur",
            "brightness",
            "clahe",
            "dilate",
            "enlarge",
            "erode",
            "extend",
            "extract",
            "flatten",
            "flip",
            "flop",
            "gamma",
            "grayscale",
            "hue",
            "kernel",
            "lightness",
            "linear",
            "median",
            "modulate",
            "negate",
            "normalize",
            "opacity",
            "position",
            "rotate",
            "saturation",
            "sharpen",
            "threshold",
            "tint",
            "trim",
            "unflatten",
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
