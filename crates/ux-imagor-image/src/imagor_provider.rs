//! `ImagorProvider`: image URLs of an Imagor server.
//!
//! Upstream: symfony/ux-imagor-image src/ImagorProvider.php

use std::any::Any;
use std::fmt;

use hmac::{Hmac, KeyInit as _, Mac as _};
use php_value::url::rawurlencode;
use php_value::{PhpArray, Value, base64};
use sha1::Sha1;
use sha2::{Sha256, Sha512};
use symfony_ux_image::provider::{PathEncoder, ProviderInterface};
use symfony_ux_image::{Error, Fit, ImageTransformation};

/// `self::FLAGS`: the operations that are filters without arguments.
const FLAGS: [&str; 4] = ["grayscale", "no_upscale", "strip_exif", "strip_metadata"];

/// `$signer`: the HMAC algorithm of the server's `IMAGOR_SIGNER_TYPE`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Signer {
    /// `sha1`.
    #[default]
    Sha1,
    /// `sha256`.
    Sha256,
    /// `sha512`.
    Sha512,
}

impl Signer {
    /// The signer of an algorithm name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "sha1" => Some(Self::Sha1),
            "sha256" => Some(Self::Sha256),
            "sha512" => Some(Self::Sha512),
            _ => None,
        }
    }

    /// `hash_hmac($signer, $data, $key, true)`.
    fn hash_hmac(self, data: &str, key: &str) -> Vec<u8> {
        macro_rules! hash_hmac {
            ($hash:ty) => {{
                // HMAC takes a key of any length
                let Ok(mut mac) = Hmac::<$hash>::new_from_slice(key.as_bytes()) else {
                    return Vec::new();
                };
                mac.update(data.as_bytes());
                mac.finalize().into_bytes().to_vec()
            }};
        }

        match self {
            Self::Sha1 => hash_hmac!(Sha1),
            Self::Sha256 => hash_hmac!(Sha256),
            Self::Sha512 => hash_hmac!(Sha512),
        }
    }
}

/// `final class ImagorProvider`.
#[derive(Clone, PartialEq, Eq)]
pub struct ImagorProvider {
    endpoint: String,
    sign_key: Option<String>,
    origin: Option<String>,
    signer: Signer,
    sign_truncate: usize,
}

/// The sign key is a `#[\SensitiveParameter]`: debug output leaves it
/// out.
impl fmt::Debug for ImagorProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImagorProvider")
            .field("endpoint", &self.endpoint)
            .field("origin", &self.origin)
            .field("signer", &self.signer)
            .field("sign_truncate", &self.sign_truncate)
            .finish_non_exhaustive()
    }
}

impl ImagorProvider {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Bridge\\Imagor\\ImagorProvider";

    /// `new ImagorProvider($endpoint, $signKey, $origin)`: `endpoint` is
    /// the base URL of the Imagor server, with its optional path prefix;
    /// `origin` is the base URL Imagor fetches the originals from, `None`
    /// passes the path to the server's own loader.
    pub fn new(endpoint: impl AsRef<str>, sign_key: Option<String>, origin: Option<&str>) -> Self {
        Self {
            endpoint: endpoint.as_ref().trim_end_matches('/').to_owned(),
            sign_key,
            origin: origin.map(|origin| origin.trim_end_matches('/').to_owned()),
            signer: Signer::default(),
            sign_truncate: 0,
        }
    }

    /// `signer: $signer, signTruncate: $signTruncate`: `truncate` is the
    /// server's `IMAGOR_SIGNER_TRUNCATE`; 0 keeps the whole signature.
    #[must_use]
    pub const fn with_signer(mut self, signer: Signer, truncate: usize) -> Self {
        self.signer = signer;
        self.sign_truncate = truncate;
        self
    }

    /// The filter of an operation: `None` for a flag that is `false`.
    fn filter(name: &str, value: &Value) -> Result<Option<String>, Error> {
        if !FLAGS.contains(&name) {
            return Ok(Some(format!(
                "{name}({})",
                Self::encode_arguments(name, value)?
            )));
        }

        match value {
            Value::Bool(flag) => Ok(flag.then(|| format!("{name}()"))),
            _ => Err(Error::invalid_argument(format!(
                "The Imagor \"{name}\" operation must be a boolean."
            ))),
        }
    }

    /// `encodeArguments()`.
    fn encode_arguments(name: &str, value: &Value) -> Result<String, Error> {
        let arguments = match value {
            Value::String(_) | Value::Int(_) | Value::Float(_) => value.to_php_string(),
            _ => None,
        }
        .map_or_else(Vec::new, |arguments| arguments.as_bytes().to_vec());

        // Keep filter delimiters out of arguments. Commas and colons are used by crop and focal.
        match String::from_utf8(arguments) {
            Ok(arguments)
                if !arguments.is_empty()
                    && arguments
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b".,:_-".contains(&byte)) =>
            {
                Ok(arguments)
            }
            _ => Err(Error::invalid_argument(format!(
                "The Imagor \"{name}\" operation has invalid arguments."
            ))),
        }
    }

    /// `resolveSource()`.
    fn resolve_source(&self, path: &str) -> String {
        self.origin.as_ref().map_or_else(
            || path.trim_start_matches('/').to_owned(),
            |origin| format!("{origin}/{}", PathEncoder::encode(path)),
        )
    }

    /// `sign()`: see <https://docs.imagor.net/security/>.
    fn sign(&self, path: &str) -> String {
        let Some(sign_key) = &self.sign_key else {
            return "unsafe".to_owned();
        };

        let mut signature = base64::encode(&self.signer.hash_hmac(path, sign_key))
            .replace('+', "-")
            .replace('/', "_");
        if self.sign_truncate > 0 {
            signature.truncate(self.sign_truncate);
        }
        signature
    }
}

/// `(string) $value`.
fn string_of(value: &Value) -> String {
    value.to_php_string().map_or_else(String::new, |string| {
        String::from_utf8_lossy(string.as_bytes()).into_owned()
    })
}

/// The operations, in their order, as filters.
fn filters(operations: &PhpArray) -> Result<Vec<String>, Error> {
    operations
        .iter()
        .filter_map(|(name, value)| {
            ImagorProvider::filter(&string_of(&name.to_value()), value).transpose()
        })
        .collect()
}

impl ProviderInterface for ImagorProvider {
    fn get_name(&self) -> String {
        "imagor".to_owned()
    }

    fn generate_url(&self, transformation: &ImageTransformation) -> Result<String, Error> {
        let mut parts = Vec::new();
        if transformation.fit == Some(Fit::Contain) {
            parts.push("fit-in".to_owned());
        }
        if transformation.width.is_some() || transformation.height.is_some() {
            parts.push(format!(
                "{}x{}",
                transformation.width.unwrap_or(0),
                transformation.height.unwrap_or(0)
            ));
        }

        let filters: Vec<String> = [
            transformation
                .quality
                .map(|quality| format!("quality({quality})")),
            transformation
                .format
                .as_ref()
                .map(|format| format!("format({format})")),
        ]
        .into_iter()
        .flatten()
        .chain(filters(&transformation.operations)?)
        .collect();
        if !filters.is_empty() {
            parts.push(format!("filters:{}", filters.join(":")));
        }

        // Encode the entire source: a storage key must not become an Imagor option,
        // and a remote URL's query must remain part of the source, not this request.
        let source = rawurlencode(self.resolve_source(&transformation.path).as_bytes());
        parts.push(String::from_utf8_lossy(&source).into_owned());
        let path = parts.join("/");

        Ok(format!("{}/{}/{path}", self.endpoint, self.sign(&path)))
    }

    fn get_supported_operations(&self) -> Vec<String> {
        [
            "background_color",
            "blur",
            "brightness",
            "contrast",
            "crop",
            "dpi",
            "fill",
            "focal",
            "grayscale",
            "hue",
            "no_upscale",
            "page",
            "rgb",
            "rotate",
            "round_corner",
            "saturation",
            "sharpen",
            "strip_exif",
            "strip_metadata",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn get_supported_formats(&self) -> Vec<String> {
        ["avif", "webp", "jpeg", "png"].map(str::to_owned).to_vec()
    }

    fn supports_auto_format(&self) -> bool {
        // Negotiation depends on server flags, not a URL parameter.
        false
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
