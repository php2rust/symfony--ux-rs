//! `ImageUrlGenerator`: generates the URL of one transformed image through
//! the active provider.
//!
//! Use it wherever a single URL is needed rather than a srcset: an Open
//! Graph image, an email, an API response or a CSS background.
//!
//! Upstream: symfony/ux-image src/ImageUrlGenerator.php

use php_value::{Key, PhpArray, Value};

use crate::exception::Error;
use crate::fit::Fit;
use crate::image_presets::{ImagePresets, TransformationOptions};
use crate::image_transformation::ImageTransformation;
use crate::php::key_string;
use crate::provider::null_provider::NullProvider;
use crate::provider::provider_interface::SharedProvider;

/// The named arguments of `generate()` after `$src`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GenerateOptions {
    /// `$width`.
    pub width: Option<i64>,
    /// `$height`.
    pub height: Option<i64>,
    /// `$fit`.
    pub fit: Option<Fit>,
    /// `$format`.
    pub format: Option<String>,
    /// `$quality`.
    pub quality: Option<i64>,
    /// Provider-specific operations, keyed by provider name.
    pub operations: PhpArray,
    /// `$preset`.
    pub preset: Option<String>,
}

impl GenerateOptions {
    /// The parameter names of `generate()` after `$src`, in order.
    pub const NAMES: [&'static str; 7] = [
        "width",
        "height",
        "fit",
        "format",
        "quality",
        "operations",
        "preset",
    ];
}

/// `final class ImageUrlGenerator`.
#[derive(Debug, Clone)]
pub struct ImageUrlGenerator {
    provider: SharedProvider,
    provider_names: Option<Vec<String>>,
    default_quality: Option<i64>,
    presets: ImagePresets,
}

impl ImageUrlGenerator {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\ImageUrlGenerator";

    /// `new ImageUrlGenerator($provider)`.
    pub fn new(provider: SharedProvider) -> Self {
        Self::with(provider, None, None, None)
    }

    /// `new ImageUrlGenerator($provider, $providerNames, $defaultQuality,
    /// $presets)`.
    ///
    /// `provider_names` are the installed providers, to reject an
    /// "operations" key that names none of them (`None` skips the check);
    /// `default_quality` is the quality of every URL that sets none itself
    /// (`None` leaves it to the provider).
    pub fn with(
        provider: SharedProvider,
        provider_names: Option<Vec<String>>,
        default_quality: Option<i64>,
        presets: Option<ImagePresets>,
    ) -> Self {
        Self {
            provider,
            provider_names,
            default_quality,
            presets: presets.unwrap_or_default(),
        }
    }

    /// `generate($src, ...)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when a value is invalid, or not
    /// supported by the active provider.
    pub fn generate(&self, src: &str, options: GenerateOptions) -> Result<String, Error> {
        let GenerateOptions {
            mut width,
            mut height,
            mut fit,
            mut format,
            mut quality,
            mut operations,
            preset,
        } = options;
        if let Some(preset) = preset {
            let merged = self.presets.merge(
                &preset,
                TransformationOptions {
                    width,
                    height,
                    fit,
                    format,
                    quality,
                    operations,
                },
            )?;
            TransformationOptions {
                width,
                height,
                fit,
                format,
                quality,
                operations,
            } = merged;
        }

        if fit.is_none() && width.is_some() && height.is_some() {
            fit = Some(Fit::Cover);
        }
        quality = quality.or(self.default_quality);
        if let Some(names) = &self.provider_names {
            Self::assert_known_providers(&operations, names, "operations")?;
        }

        if self.provider.is::<NullProvider>() {
            return self.provider.generate_url(&ImageTransformation::with(
                src,
                width,
                height,
                fit,
                format,
                quality,
                PhpArray::new(),
            )?);
        }

        if let Some(format) = &format {
            self.assert_supported_format(format)?;
        }

        let operations = self.resolve_operations(&operations)?;
        self.provider.generate_url(&ImageTransformation::with(
            src, width, height, fit, format, quality, operations,
        )?)
    }

    /// `ImageUrlGenerator::assertKnownProviders($operations,
    /// $providerNames, $option)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when a key names no installed
    /// provider.
    pub fn assert_known_providers(
        operations: &PhpArray,
        provider_names: &[String],
        option: &str,
    ) -> Result<(), Error> {
        for name in operations.keys() {
            // in_array(..., true): an int key never matches a name.
            let known = matches!(name, Key::Str(_)) && provider_names.contains(&key_string(name));
            if !known {
                return Err(Error::invalid_argument(format!(
                    "The \"{option}\" option has a \"{}\" key, which is not an installed image provider (installed: \"{}\").",
                    key_string(name),
                    provider_names.join("\", \"")
                )));
            }
        }
        Ok(())
    }

    fn assert_supported_format(&self, format: &str) -> Result<(), Error> {
        let supported = self.provider.get_supported_formats();
        if format == "auto" && self.provider.supports_auto_format() {
            return Ok(());
        }
        if !supported.iter().any(|s| s == format) {
            return Err(Error::invalid_argument(format!(
                "The image format \"{format}\" is not supported by the \"{}\" provider (supported: \"{}\").",
                self.provider.get_name(),
                supported.join("\", \"")
            )));
        }
        Ok(())
    }

    fn resolve_operations(&self, operations: &PhpArray) -> Result<PhpArray, Error> {
        let name = self.provider.get_name();
        let resolved = match operations.get(&Key::from(name.as_str())) {
            None | Some(Value::Null) => PhpArray::new(),
            Some(Value::Array(resolved)) => resolved.clone(),
            Some(other) => {
                return Err(Error::invalid_argument(format!(
                    "The \"operations.{name}\" option must be a map of operation names to values, \"{}\" given.",
                    other.debug_type()
                )));
            }
        };

        let supported = self.provider.get_supported_operations();
        for operation in resolved.keys() {
            let known =
                matches!(operation, Key::Str(_)) && supported.contains(&key_string(operation));
            if !known {
                return Err(Error::invalid_argument(format!(
                    "The image operation \"{}\" is not supported by the \"{name}\" provider (supported: \"{}\").",
                    key_string(operation),
                    supported.join("\", \"")
                )));
            }
        }
        Ok(resolved)
    }
}
