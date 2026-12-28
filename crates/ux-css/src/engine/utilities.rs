//! Port of `Symfony\UX\Css\Engine\Utilities` (internal).
//!
//! Upstream: symfony/ux-css src/Engine/Utilities.php

use std::fmt;

use indexmap::{IndexMap, IndexSet};
use php_value::{Key, PhpArray, Value};

use crate::engine::tokens::Tokens;
use crate::engine::transform_args::TransformArgs;
use crate::engine::utility::Utility;
use crate::engine::{js_value, property_name};
use crate::exception::Error;
use crate::php;

/// The prefix of a probed token category.
const CATEGORY: &str = "__category:";

/// The transform of a utility: the styles for a value, `None` for none.
pub type Transform =
    Box<dyn Fn(&Value, &TransformArgs<'_>) -> Result<Option<PhpArray>, Error> + Send + Sync>;

/// Transforms, indexed by property.
pub type Transforms = IndexMap<String, Transform>;

/// How a utility turns its value into styles.
enum UtilityTransform {
    /// A transform.
    Transform(Transform),
    /// A `colorPalette`.
    ColorPalette,
    /// A transform that is not ported.
    Unsupported,
}

/// What `transform()` gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Transformed {
    /// `className`.
    pub class_name: String,
    /// `styles`.
    pub styles: PhpArray,
    /// `layer`.
    pub layer: Option<String>,
}

/// `Utilities`.
#[expect(clippy::struct_field_names, reason = "the names of upstream")]
pub struct Utilities {
    /// `$tokens`.
    pub tokens: Tokens,
    separator: String,
    utilities: IndexMap<String, Utility>,
    shorthands: IndexMap<String, String>,
    transforms: IndexMap<String, UtilityTransform>,
}

impl fmt::Debug for Utilities {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Utilities")
            .field("separator", &self.separator)
            .field("utilities", &self.utilities)
            .field("shorthands", &self.shorthands)
            .finish_non_exhaustive()
    }
}

impl Utilities {
    /// `new Utilities($config, $separator, $tokens, $transforms)`: `config`
    /// is the `utilities` section of a Panda config, and `transforms` holds
    /// the transforms of the utilities whose config only names one.
    pub fn new(
        config: &PhpArray,
        separator: &str,
        tokens: Tokens,
        mut transforms: Transforms,
    ) -> Result<Self, Error> {
        let mut this = Self {
            tokens,
            separator: separator.to_owned(),
            utilities: IndexMap::new(),
            shorthands: IndexMap::new(),
            transforms: IndexMap::new(),
        };
        for (property, utility) in config {
            let property = js_value::key_text(property)?.into_owned();
            let empty = PhpArray::new();
            let utility = utility.as_array().unwrap_or(&empty);
            let shorthands = php::texts(php::get(utility, "shorthand"))?;
            for shorthand in &shorthands {
                this.shorthands.insert(shorthand.clone(), property.clone());
            }
            if let Some(transform) = php::get(utility, "transform") {
                let color_mix = transform
                    .as_array()
                    .map(|transform| php::get_text(transform, "colorMix"))
                    .transpose()?
                    .flatten();
                let transform = color_mix
                    .map(|property| color_mix_transform(property.to_owned()))
                    .or_else(|| transforms.swap_remove(&property))
                    .map_or(UtilityTransform::Unsupported, UtilityTransform::Transform);
                this.transforms.insert(property.clone(), transform);
            }
            this.utilities.insert(
                property.clone(),
                Utility {
                    property,
                    class_name: php::get_text(utility, "className")?.map(str::to_owned),
                    shorthands,
                    values: php::get(utility, "values").cloned().unwrap_or(Value::Null),
                    layer: php::get_text(utility, "layer")?.map(str::to_owned),
                },
            );
        }
        let palettes = this.tokens.color_palette_names();
        if !palettes.is_empty() {
            this.utilities.insert(
                "colorPalette".to_owned(),
                Utility {
                    property: "colorPalette".to_owned(),
                    class_name: None,
                    shorthands: Vec::new(),
                    values: Value::Array(php::text_list(palettes)),
                    layer: None,
                },
            );
            this.transforms
                .insert("colorPalette".to_owned(), UtilityTransform::ColorPalette);
        }
        Ok(this)
    }

    /// `resolveShorthand()`.
    #[must_use]
    pub fn resolve_shorthand<'a>(&'a self, property: &'a str) -> &'a str {
        self.shorthands
            .get(property)
            .map_or(property, |property| property)
    }

    /// `get()`.
    #[must_use]
    pub fn get(&self, property: &str) -> Option<&Utility> {
        self.utilities.get(self.resolve_shorthand(property))
    }

    /// `getPropertyKeys()`: port of `Utility::getPropertyKeys()`: every
    /// value a utility declares, like the `*` of Panda's staticCss expands
    /// to.
    pub fn property_keys(&self, property: &str) -> Result<Vec<String>, Error> {
        let mut keys = IndexSet::new();
        match self.utilities.get(property).map(|utility| &utility.values) {
            Some(Value::String(category)) => {
                keys.extend(self.category_keys(js_value::text(category.as_bytes())?));
            }
            Some(Value::Array(values)) if php::get(values, "__function").is_some() => {
                for key in php::get_array(values, "probe")
                    .into_iter()
                    .flat_map(PhpArray::keys)
                {
                    let key = js_value::key_text(key)?;
                    match key.strip_prefix(CATEGORY) {
                        Some(category) => keys.extend(self.category_keys(category)),
                        None => {
                            keys.insert(key.into_owned());
                        }
                    }
                }
            }
            Some(Value::Array(values)) if values.is_list() => {
                for value in values.values() {
                    keys.insert(php::strval(value)?);
                }
            }
            Some(Value::Array(values)) => {
                for key in values.keys() {
                    keys.insert(js_value::key_text(key)?.into_owned());
                }
            }
            _ => {}
        }
        Ok(js_value::object_keys(keys))
    }

    /// The names of the values of a token category.
    fn category_keys(&self, category: &str) -> Vec<String> {
        self.tokens
            .category_values(category)
            .map_or_else(Vec::new, |values| values.keys().cloned().collect())
    }

    /// `getClassName()`.
    #[must_use]
    pub fn class_name(&self, property: &str) -> String {
        self.get(property)
            .and_then(|utility| utility.class_name.clone())
            .unwrap_or_else(|| property_name::to_css(self.resolve_shorthand(property)))
    }

    /// `transform()`: port of `Utility::transform()`
    /// (packages/core/src/utility.ts); an error when the utility relies on
    /// a transform that is not ported.
    pub fn transform(&self, property: &str, value: &Value) -> Result<Transformed, Error> {
        let property = self.resolve_shorthand(property);
        let utility = self.utilities.get(property);

        let text = js_value::to_string(value)?;
        let style_value = if matches!(value, Value::String(_)) {
            Value::from(self.tokens.expand_references(arbitrary_value(&text))?)
        } else {
            value.clone()
        };

        let prefix = utility
            .and_then(|utility| utility.class_name.clone())
            .filter(|class_name| !class_name.is_empty())
            .unwrap_or_else(|| property_name::to_css(property));
        let class_name = format!("{prefix}{}{}", self.separator, text.replace(' ', "_"));

        let raw = match utility {
            Some(utility) => self.raw_value(utility, &style_value)?,
            None => style_value.clone(),
        };
        let styles = match self.transforms.get(property) {
            Some(UtilityTransform::Transform(transform)) => {
                transform(&raw, &TransformArgs::new(&style_value, &self.tokens))?
                    .unwrap_or_default()
            }
            Some(UtilityTransform::ColorPalette) => self
                .tokens
                .color_palette(&js_value::to_string(&raw)?)
                .cloned()
                .unwrap_or_default(),
            Some(UtilityTransform::Unsupported) => {
                return Err(Error::UnsupportedStyle(format!(
                    "The \"{property}\" utility relies on a transform, which is not supported yet."
                )));
            }
            None => {
                let var = match &raw {
                    Value::String(raw) if property.starts_with("--") => {
                        self.tokens.get_var(js_value::text(raw.as_bytes())?)
                    }
                    _ => None,
                };
                let mut styles = PhpArray::new();
                styles.insert(property, var.map_or(raw, Value::from));
                styles
            }
        };
        Ok(Transformed {
            class_name,
            styles,
            layer: utility
                .and_then(|utility| utility.layer.clone())
                .filter(|layer| !layer.is_empty()),
        })
    }

    /// `getRawValue()`: port of `Utility::getPropertyRawValue()`.
    fn raw_value(&self, utility: &Utility, value: &Value) -> Result<Value, Error> {
        let name = || js_value::to_string(value);
        let raw = match &utility.values {
            Value::String(category) if !category.as_bytes().is_empty() => self
                .tokens
                .category_values(js_value::text(category.as_bytes())?)
                .and_then(|values| values.get(&name().ok()?))
                .map(|var| Value::from(var.as_str())),
            Value::Array(values) if !values.is_list() => {
                if php::get(values, "__function").is_some() {
                    self.probed_value(utility, values, &name()?)?
                } else if php::get(values, "type").is_some_and(js_value::is_truthy) {
                    None
                } else {
                    values.get(&Key::from(name()?)).cloned()
                }
            }
            _ => None,
        };
        Ok(raw
            .filter(js_value::is_truthy)
            .unwrap_or_else(|| value.clone()))
    }

    /// The value a probed function gives for a name.
    fn probed_value(
        &self,
        utility: &Utility,
        values: &PhpArray,
        name: &str,
    ) -> Result<Option<Value>, Error> {
        let Some(probe) = php::get_array(values, "probe") else {
            return Err(Error::UnsupportedStyle(format!(
                "The \"{}\" utility computes its values with a function, which is not supported yet.",
                utility.property
            )));
        };
        let mut value = None;
        for (key, entry) in probe {
            let key = js_value::key_text(key)?;
            if let Some(category) = key.strip_prefix(CATEGORY) {
                if let Some(var) = self
                    .tokens
                    .category_values(category)
                    .and_then(|values| values.get(name))
                {
                    value = Some(Value::from(var.as_str()));
                }
            } else if key == name {
                value = Some(entry.clone());
            }
        }
        Ok(value)
    }
}

/// `colorMixTransform()`: port of `createColorMixTransform()`
/// (packages/preset-base/src/color-mix-transform.ts).
pub fn color_mix_transform(property: String) -> Transform {
    Box::new(move |value, args| color_mix_styles(&property, value, args).map(Some))
}

/// The styles that `colorMixTransform()` gives.
pub fn color_mix_styles(
    property: &str,
    value: &Value,
    args: &TransformArgs<'_>,
) -> Result<PhpArray, Error> {
    let mut styles = PhpArray::new();
    match args.color_mix(value)? {
        None => styles.insert(property, value.clone()),
        Some(mix) => {
            styles.insert(format!("--mix-{property}"), Value::from(mix.value));
            styles.insert(
                property,
                Value::from(format!("var(--mix-{property}, {})", mix.color)),
            );
        }
    }
    Ok(styles)
}

/// `arbitraryValue()`: port of `getArbitraryValue()`
/// (packages/shared/src/arbitrary-value.ts).
fn arbitrary_value(value: &str) -> &str {
    let value = js_value::trim(value);
    let Some(inner) = value
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
    else {
        return value;
    };
    let mut depth = 0_usize;
    for c in inner.chars() {
        match c {
            '[' => depth += 1,
            ']' if depth == 0 => return value,
            ']' => depth -= 1,
            _ => {}
        }
    }
    if depth == 0 {
        js_value::trim(inner)
    } else {
        value
    }
}
