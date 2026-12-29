//! Port of `Symfony\UX\Css\Engine\ClassNameGenerator` (internal): the
//! `css()` of Panda's generated runtime (packages/shared/src/classname.ts),
//! class names only, from precomputed tables.
//!
//! Upstream: symfony/ux-css src/Engine/ClassNameGenerator.php

use indexmap::{IndexMap, IndexSet};
use php_value::{Key, PhpArray, Value};

use crate::engine::breakpoints::Breakpoints;
use crate::engine::conditions::{ConditionSources, Conditions, arbitrary};
use crate::engine::{js_value, property_name, style_encoder};
use crate::exception::Error;
use crate::php;

/// The classes of a style hash, each mapped to its merge key.
pub type Classes = IndexMap<String, String>;

/// The tables of a [`ClassNameGenerator`]: what its constructor takes, and
/// `toArray()` gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassNameTables {
    /// `$classNames`: class name of each utility, indexed by property.
    pub class_names: IndexMap<String, String>,
    /// `$shorthands`: property of each shorthand, indexed by shorthand.
    pub shorthands: IndexMap<String, String>,
    /// `$conditionNames`: every condition key: `_hover`, breakpoints and
    /// their ranges, containers, themes.
    pub condition_names: IndexSet<String>,
    /// `$breakpointKeys`: `base` then the breakpoints, smallest first, for
    /// responsive arrays.
    pub breakpoint_keys: Vec<String>,
    /// `$separator`.
    pub separator: String,
    /// `$prefix`.
    pub prefix: String,
}

impl Default for ClassNameTables {
    fn default() -> Self {
        Self {
            class_names: IndexMap::new(),
            shorthands: IndexMap::new(),
            condition_names: IndexSet::new(),
            breakpoint_keys: Vec::new(),
            separator: "_".to_owned(),
            prefix: String::new(),
        }
    }
}

/// `ClassNameGenerator`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassNameGenerator {
    tables: ClassNameTables,
}

impl ClassNameGenerator {
    /// `new ClassNameGenerator(...$tables)`.
    #[must_use]
    pub const fn new(tables: ClassNameTables) -> Self {
        Self { tables }
    }

    /// `fromPandaConfig()`.
    pub fn from_panda_config(config: &PhpArray) -> Result<Self, Error> {
        if php::get(config, "hash").is_some_and(Value::is_truthy) {
            return Err(Error::UnsupportedStyle(
                "Hashed class names are not supported.".to_owned(),
            ));
        }
        let mut class_names = IndexMap::new();
        let mut shorthands = IndexMap::new();
        let has_shorthands = !matches!(php::get(config, "shorthands"), Some(Value::Bool(false)));
        for (property, utility) in php::get_array(config, "utilities").into_iter().flatten() {
            let Some(utility) = utility.as_array() else {
                continue;
            };
            let property = js_value::key_text(property)?.into_owned();
            if has_shorthands {
                for shorthand in php::texts(php::get(utility, "shorthand"))? {
                    shorthands.insert(shorthand, property.clone());
                }
            }
            if let Some(class_name) =
                php::get_text(utility, "className")?.filter(|name| !name.is_empty())
            {
                class_names.insert(property, class_name.to_owned());
            }
        }
        let breakpoints = Breakpoints::new(&php::path_array(config, ["theme", "breakpoints"]))?;
        let breakpoint_keys = breakpoints.keys.clone();
        let conditions = conditions_of(config, breakpoints)?;
        Ok(Self::new(ClassNameTables {
            class_names,
            shorthands,
            condition_names: conditions.names().map(str::to_owned).collect(),
            breakpoint_keys,
            separator: php::get_text(config, "separator")?
                .unwrap_or("_")
                .to_owned(),
            prefix: prefix(config, "className")?.to_owned(),
        }))
    }

    /// `toArray()`.
    #[must_use]
    pub const fn tables(&self) -> &ClassNameTables {
        &self.tables
    }

    /// `generate()`.
    pub fn generate(&self, styles: &PhpArray) -> Result<String, Error> {
        let classes: Vec<String> = self.classes(styles)?.into_keys().collect();
        Ok(classes.join(" "))
    }

    /// `classes()`: the merge key of each class, indexed by class.
    pub fn classes(&self, styles: &PhpArray) -> Result<IndexMap<String, String>, Error> {
        let mut styles = styles.clone();
        if let Some(Value::Array(base)) = styles.remove(&Key::from("base")) {
            for (key, value) in &base {
                styles.insert(key.clone(), value.clone());
            }
        }
        let mut classes = IndexMap::new();
        self.walk(&self.normalize(&styles)?, &mut Vec::new(), &mut classes)?;
        Ok(classes)
    }

    /// `merge()`.
    pub fn merge(&self, styles: &[&PhpArray]) -> Result<PhpArray, Error> {
        let styles: Vec<&PhpArray> = styles
            .iter()
            .copied()
            .filter(|style| !style.is_list())
            .collect();
        if let [style] = styles.as_slice() {
            return Ok((*style).clone());
        }
        let mut merged = PhpArray::new();
        for style in styles {
            merge_props(&mut merged, &self.normalize(style)?);
        }
        Ok(merged)
    }

    /// `$shorthands[$key] ?? $key`.
    fn resolve_shorthand<'a>(&'a self, key: &'a str) -> &'a str {
        self.tables
            .shorthands
            .get(key)
            .map_or(key, |property| property)
    }

    /// `normalize()`.
    fn normalize(&self, styles: &PhpArray) -> Result<PhpArray, Error> {
        style_encoder::normalize(styles, &self.tables.breakpoint_keys, &|key| {
            self.resolve_shorthand(key).to_owned()
        })
    }

    /// `walk()`.
    fn walk(
        &self,
        styles: &PhpArray,
        path: &mut Vec<String>,
        classes: &mut IndexMap<String, String>,
    ) -> Result<(), Error> {
        for (key, value) in styles {
            path.push(js_value::key_text(key)?.into_owned());
            match value {
                Value::Array(nested) => self.walk(nested, path, classes)?,
                Value::Null => {}
                value => self.add_class(path, value, classes)?,
            }
            path.pop();
        }
        Ok(())
    }

    /// `addClass()`.
    fn add_class(
        &self,
        path: &[String],
        value: &Value,
        classes: &mut IndexMap<String, String>,
    ) -> Result<(), Error> {
        style_encoder::assert_scalar(value, path)?;
        let mut text = js_value::to_string(value)?;
        let important = matches!(value, Value::String(_)) && text.contains('!');
        if matches!(value, Value::String(_)) {
            let collapsed = js_value::collapse_whitespace(&text);
            text = js_value::trim(&js_value::remove_important(&collapsed)).replace(' ', "_");
        }

        let (conditions, keys): (Vec<&String>, Vec<&String>) = path.iter().partition(|key| {
            *key == "base"
                || self.tables.condition_names.contains(*key)
                || key.starts_with('@')
                || key.contains('&')
        });
        let mut parts = keys.into_iter().chain(conditions);
        let property = parts.next().map_or("", String::as_str);
        let mut prefix = String::new();
        for condition in parts.filter(|condition| *condition != "base") {
            prefix.push_str(&self.finalize(condition));
            prefix.push(':');
        }

        let utility = self.resolve_shorthand(property);
        let mut class = prefix.clone();
        if !self.tables.prefix.is_empty() {
            class.push_str(&self.tables.prefix);
            class.push('-');
        }
        match self.tables.class_names.get(utility) {
            Some(class_name) => class.push_str(class_name),
            None => class.push_str(&property_name::to_css(utility)),
        }
        class.push_str(&self.tables.separator);
        class.push_str(&text);
        if important {
            class.push('!');
        }
        classes
            .entry(class)
            .or_insert_with(|| format!("{prefix}{utility}"));
        Ok(())
    }

    /// `finalize()`.
    fn finalize(&self, condition: &str) -> String {
        if self.tables.condition_names.contains(condition) {
            condition.strip_prefix('_').unwrap_or(condition).to_owned()
        } else if condition.contains(['&', '@']) {
            arbitrary(condition)
        } else {
            condition.to_owned()
        }
    }
}

/// `mergeProps()`.
fn merge_props(base: &mut PhpArray, overrides: &PhpArray) {
    for (key, value) in overrides {
        if ["__proto__", "constructor", "prototype"]
            .iter()
            .any(|name| *key == Key::from(*name))
        {
            continue;
        }
        if let Value::Array(nested) = value
            && let Some(Value::Array(base)) = base.get_mut(key)
        {
            merge_props(base, nested);
        } else {
            base.insert(key.clone(), value.clone());
        }
    }
}

/// `new Conditions()` for a Panda config.
pub(crate) fn conditions_of(
    config: &PhpArray,
    breakpoints: Breakpoints,
) -> Result<Conditions, Error> {
    let empty = PhpArray::new();
    let theme = php::get_array(config, "theme").unwrap_or(&empty);
    Conditions::new(
        php::get_array(config, "conditions").unwrap_or(&empty),
        breakpoints,
        &ConditionSources {
            container_sizes: php::get_array(theme, "containerSizes")
                .cloned()
                .unwrap_or_default(),
            container_names: php::texts(php::get(theme, "containerNames"))?,
            themes: php::get_array(config, "themes")
                .cloned()
                .unwrap_or_default(),
        },
    )
}

/// The `prefix` of a Panda config, or its `$part` when it is an array.
pub(crate) fn prefix<'a>(config: &'a PhpArray, part: &str) -> Result<&'a str, Error> {
    let prefix = match php::get_array(config, "prefix") {
        Some(prefix) => php::get_text(prefix, part)?,
        None => php::get_text(config, "prefix")?,
    };
    Ok(prefix.unwrap_or_default())
}
