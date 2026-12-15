//! `ImagePresets`: the named sets of transformations of
//! `ux_image.presets`, merged under the options a call gives.
//!
//! Upstream: symfony/ux-image src/ImagePresets.php

use php_value::{Key, PhpArray, Value};

use crate::exception::Error;
use crate::fit::Fit;
use crate::php::{array_replace_recursive, join_keys, key_string, scalar_string};
use crate::twig::render_options_factory;

const SCALAR_OPTIONS: [&str; 5] = ["width", "height", "fit", "format", "quality"];

/// The options a preset fills: `array{width: ?int, height: ?int, fit:
/// ?Fit, format: ?string, quality: ?int, operations: array}`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TransformationOptions {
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
    /// Provider names to operation maps (`array<string, array<string,
    /// scalar|null>|null>` on the way in).
    pub operations: PhpArray,
}

/// One validated preset.
#[derive(Debug, Clone, Default, PartialEq)]
struct Preset {
    width: Option<i64>,
    height: Option<i64>,
    fit: Option<Fit>,
    format: Option<String>,
    quality: Option<i64>,
    operations: Option<PhpArray>,
}

/// `final class ImagePresets`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImagePresets {
    presets: Vec<(String, Preset)>,
}

impl ImagePresets {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\ImagePresets";

    /// `new ImagePresets($presets)`: preset names to option arrays. A
    /// `fit` is a string or a [`Fit`] case ([`Fit::to_value`]).
    pub fn new(presets: &PhpArray) -> Result<Self, Error> {
        let mut out = Vec::new();
        for (name, preset) in presets.iter() {
            let name = key_string(name);
            out.push((name.clone(), Self::assert_valid(&name, preset)?));
        }
        Ok(Self { presets: out })
    }

    /// `merge($name, $options)`.
    pub fn merge(
        &self,
        name: &str,
        mut options: TransformationOptions,
    ) -> Result<TransformationOptions, Error> {
        let preset = self
            .presets
            .iter()
            .find(|(preset, _)| preset == name)
            .map(|(_, preset)| preset)
            .ok_or_else(|| self.unknown_preset(name))?;

        options.width = options.width.or(preset.width);
        options.height = options.height.or(preset.height);
        options.fit = options.fit.or(preset.fit);
        if options.format.is_none() {
            options.format.clone_from(&preset.format);
        }
        options.quality = options.quality.or(preset.quality);
        let given = without_nulls(&options.operations);
        let preset_operations = preset.operations.clone().unwrap_or_default();
        options.operations = if given.is_empty() {
            preset_operations
        } else {
            array_replace_recursive(&preset_operations, &given)
        };
        Ok(options)
    }

    fn assert_valid(name: &str, preset: &Value) -> Result<Preset, Error> {
        let Value::Array(preset) = preset else {
            return Err(Error::invalid_argument(format!(
                "The \"{name}\" image preset must be an array, \"{}\" given.",
                preset.debug_type()
            )));
        };

        let known = [SCALAR_OPTIONS.as_slice(), &["operations"]].concat();
        let unknown: Vec<&Key> = preset
            .keys()
            .filter(|key| !known.contains(&key_string(key).as_str()))
            .collect();
        if !unknown.is_empty() {
            return Err(Error::invalid_argument(format!(
                "Unknown option \"{}\" in the \"{name}\" image preset: expected one of \"{}\".",
                join_keys(unknown),
                known.join("\", \"")
            )));
        }

        let get = |option: &str| {
            preset
                .get(&Key::from(option))
                .filter(|value| !matches!(value, Value::Null))
        };
        for (option, kind) in [
            ("width", "int"),
            ("height", "int"),
            ("format", "string"),
            ("quality", "int"),
        ] {
            if let Some(value) = get(option)
                && value.debug_type() != kind
            {
                return Err(Error::invalid_argument(format!(
                    "The \"{option}\" option of the \"{name}\" image preset must be of type \"{kind}\", \"{}\" given.",
                    value.debug_type()
                )));
            }
        }

        let operations = match get("operations") {
            None => None,
            Some(Value::Array(operations))
                if operations
                    .iter()
                    .all(|(_, map)| matches!(map, Value::Array(_))) =>
            {
                Some(operations.clone())
            }
            Some(_) => {
                return Err(Error::invalid_argument(format!(
                    "The \"operations\" option of the \"{name}\" image preset must map provider names to operation maps."
                )));
            }
        };

        let fit = match get("fit") {
            None => None,
            Some(value) => match Fit::from_php(value) {
                Some(fit) => Some(fit),
                None => Some(render_options_factory::fit(&scalar_string(value))?),
            },
        };
        let int = |option: &str| match get(option) {
            Some(Value::Int(value)) => Some(*value),
            _ => None,
        };
        Ok(Preset {
            width: int("width"),
            height: int("height"),
            fit,
            format: get("format").map(scalar_string),
            quality: int("quality"),
            operations,
        })
    }

    fn unknown_preset(&self, name: &str) -> Error {
        if self.presets.is_empty() {
            return Error::invalid_argument(format!(
                "The image preset \"{name}\" does not exist, no preset is defined under \"ux_image.presets\"."
            ));
        }
        let defined: Vec<&str> = self.presets.iter().map(|(name, _)| name.as_str()).collect();
        Error::invalid_argument(format!(
            "The image preset \"{name}\" does not exist (defined: \"{}\").",
            defined.join("\", \"")
        ))
    }
}

/// `withoutNulls($operations)`.
fn without_nulls(operations: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for (provider, values) in operations.iter() {
        match values {
            Value::Null => {}
            Value::Array(values) => {
                let mut kept = PhpArray::new();
                for (key, value) in values.iter() {
                    if !matches!(value, Value::Null) {
                        kept.insert(key.clone(), value.clone());
                    }
                }
                out.insert(provider.clone(), Value::Array(kept));
            }
            other => out.insert(provider.clone(), other.clone()),
        }
    }
    out
}
