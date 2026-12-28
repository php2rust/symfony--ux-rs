//! Port of `Symfony\UX\Css\Engine\Engine` (internal): the build path of a
//! Panda config, each part created on first use.
//!
//! Upstream: symfony/ux-css src/Engine/Engine.php

use std::fmt;
use std::sync::OnceLock;

use indexmap::IndexMap;
use php_value::{PhpArray, Value};

use crate::engine::breakpoints::Breakpoints;
use crate::engine::class_name_generator::{ClassNameGenerator, conditions_of, prefix};
use crate::engine::conditions::Conditions;
use crate::engine::css::Root;
use crate::engine::grouped_styles::GroupedStyles;
use crate::engine::preset::base_transforms;
use crate::engine::style_decoder::StyleDecoder;
use crate::engine::style_encoder::StyleEncoder;
use crate::engine::stylesheet::Stylesheet;
use crate::engine::token_css::{self, TokenCss};
use crate::engine::tokens::{Tokens, TokensOptions};
use crate::engine::utilities::{Transforms, Utilities};
use crate::engine::{js_value, panda_config, reset_css};
use crate::exception::Error;
use crate::php;

/// `Engine`.
pub struct Engine {
    config: PhpArray,
    transforms: Box<dyn Fn() -> Transforms + Send + Sync>,
    utilities: OnceLock<Utilities>,
    conditions: OnceLock<Conditions>,
    class_name_generator: OnceLock<ClassNameGenerator>,
}

impl fmt::Debug for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Engine")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

/// `$cell ??= $create()`.
fn get_or_create<T>(
    cell: &OnceLock<T>,
    create: impl FnOnce() -> Result<T, Error>,
) -> Result<&T, Error> {
    if let Some(value) = cell.get() {
        return Ok(value);
    }
    let value = create()?;
    Ok(cell.get_or_init(|| value))
}

impl Engine {
    /// `new Engine($config)`: with the transforms of the base preset.
    #[must_use]
    pub fn new(config: PhpArray) -> Self {
        Self::with_transforms(config, base_transforms::all)
    }

    /// `new Engine($config, $transforms)`.
    #[must_use]
    pub fn with_transforms(
        config: PhpArray,
        transforms: impl Fn() -> Transforms + Send + Sync + 'static,
    ) -> Self {
        Self {
            config,
            transforms: Box::new(transforms),
            utilities: OnceLock::new(),
            conditions: OnceLock::new(),
            class_name_generator: OnceLock::new(),
        }
    }

    /// `fromProjectConfig()`: the project part of a Panda config, see
    /// [`panda_config::create()`].
    #[must_use]
    pub fn from_project_config(project: &PhpArray) -> Self {
        Self::new(panda_config::create(project))
    }

    /// `config()`.
    #[must_use]
    pub const fn config(&self) -> &PhpArray {
        &self.config
    }

    /// `breakpoints()`.
    pub fn breakpoints(&self) -> Result<&Breakpoints, Error> {
        Ok(&self.conditions()?.breakpoints)
    }

    /// `tokens()`.
    pub fn tokens(&self) -> Result<&Tokens, Error> {
        Ok(&self.utilities()?.tokens)
    }

    /// The tokens of the config.
    fn create_tokens(&self) -> Result<Tokens, Error> {
        let empty = PhpArray::new();
        let theme = php::get_array(&self.config, "theme").unwrap_or(&empty);
        let section = |name| php::get_array(theme, name).unwrap_or(&empty);
        let hash = match php::get(&self.config, "hash") {
            Some(Value::Array(hash)) => php::get(hash, "cssVar"),
            hash => hash,
        };
        Tokens::new(
            section("tokens"),
            section("semanticTokens"),
            section("breakpoints"),
            TokensOptions {
                prefix: prefix(&self.config, "cssVar")?.to_owned(),
                hash: hash.is_some_and(Value::is_truthy),
                color_palette: section("colorPalette").clone(),
            },
        )
    }

    /// `utilities()`.
    pub fn utilities(&self) -> Result<&Utilities, Error> {
        get_or_create(&self.utilities, || {
            let empty = PhpArray::new();
            Utilities::new(
                php::get_array(&self.config, "utilities").unwrap_or(&empty),
                php::get_text(&self.config, "separator")?.unwrap_or("_"),
                self.create_tokens()?,
                (self.transforms)(),
            )
        })
    }

    /// `conditions()`.
    pub fn conditions(&self) -> Result<&Conditions, Error> {
        get_or_create(&self.conditions, || {
            let breakpoints = php::path_array(&self.config, ["theme", "breakpoints"]);
            conditions_of(&self.config, Breakpoints::new(&breakpoints)?)
        })
    }

    /// `encoder()`.
    pub fn encoder(&self) -> Result<StyleEncoder<'_>, Error> {
        Ok(StyleEncoder::new(self.utilities()?, self.conditions()?))
    }

    /// `decoder()`.
    pub fn decoder(&self) -> Result<StyleDecoder<'_>, Error> {
        Ok(StyleDecoder::new(
            self.utilities()?,
            self.conditions()?,
            prefix(&self.config, "className")?,
        ))
    }

    /// `classNames()`: the classes of a style hash, named like the
    /// selectors of the CSS this engine writes.
    pub fn class_names(&self, styles: &PhpArray) -> Result<String, Error> {
        let classes: Vec<String> = self.classes(styles)?.into_keys().collect();
        Ok(classes.join(" "))
    }

    /// `classes()`: the classes of a style hash, each with the key under
    /// which a later class of the same property replaces it.
    pub fn classes(&self, styles: &PhpArray) -> Result<IndexMap<String, String>, Error> {
        let conditions = self.conditions()?;
        let utilities = self.utilities()?;
        let mut classes = IndexMap::new();
        for style in self.decoder()?.decode(&self.encoder()?.encode(styles)?)? {
            let mut key = String::new();
            for condition in conditions.finalize(&style.entry.conditions) {
                key.push_str(&condition);
                key.push(':');
            }
            key.push_str(utilities.resolve_shorthand(&style.entry.property));
            classes.entry(style.html_class).or_insert(key);
        }
        Ok(classes)
    }

    /// `classNameGenerator()`: the generator of the runtime, built from the
    /// same config.
    pub fn class_name_generator(&self) -> Result<&ClassNameGenerator, Error> {
        get_or_create(&self.class_name_generator, || {
            ClassNameGenerator::from_panda_config(&self.config)
        })
    }

    /// `tokenCss()`, and its `nodes()`.
    pub fn token_css(&self) -> Result<Root, Error> {
        let root = php::get_text(&self.config, "cssVarRoot")?;
        TokenCss::new(
            self.tokens()?,
            self.conditions()?,
            root.unwrap_or(token_css::DEFAULT_ROOT),
        )
        .nodes()
    }

    /// `hasPreflight()`: whether the config asks for the reset layer, like
    /// Panda's `preflight` option.
    #[must_use]
    pub fn has_preflight(&self) -> bool {
        php::get(&self.config, "preflight").is_some_and(js_value::is_truthy)
    }

    /// `resetCss()`, and its `nodes()`.
    pub fn reset_css(&self) -> Result<Root, Error> {
        let styles = GroupedStyles::new(
            self.utilities()?,
            self.conditions()?,
            self.encoder()?,
            self.decoder()?,
        );
        let preflight = php::get(&self.config, "preflight");
        reset_css::nodes(&styles, preflight.unwrap_or(&Value::Bool(true)))
    }

    /// `stylesheet()`.
    pub fn stylesheet(&self) -> Result<Stylesheet<'_>, Error> {
        Ok(Stylesheet::new(Some(self.breakpoints()?)))
    }
}
