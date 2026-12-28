//! Port of `Symfony\UX\Css\CssClassList`.
//!
//! Upstream: symfony/ux-css src/CssClassList.php

use std::collections::HashSet;

use indexmap::IndexMap;
use php_value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use twig::Error;
use twig_html_extra::html_attr::{ATTRIBUTE_VALUE_INTERFACE, MERGEABLE_INTERFACE, to_thrown};

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Css\\CssClassList";

/// The classes of a style hash, each mapped to its merge key.
pub type Classes = IndexMap<String, String>;

/// A class with its merge key, or a raw string.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Item {
    Class(String, String),
    Raw(PhpString),
}

/// The content of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Content {
    /// A list that holds no raw string.
    Classes(Classes),
    /// A merged list.
    Items(Vec<Item>),
}

/// `CssClassList`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CssClassList(Content);

impl CssClassList {
    /// `new CssClassList($classes)`: each class mapped to its merge key.
    #[must_use]
    pub const fn new(classes: Classes) -> Self {
        Self(Content::Classes(classes))
    }

    /// `getValue()`: `None` for a list without classes.
    #[must_use]
    pub fn get_value(&self) -> Option<PhpString> {
        let classes: Vec<&[u8]> = match &self.0 {
            Content::Classes(classes) => classes.keys().map(String::as_bytes).collect(),
            Content::Items(items) => items
                .iter()
                .map(|item| match item {
                    Item::Class(class, _) => class.as_bytes(),
                    Item::Raw(raw) => raw.as_bytes(),
                })
                .collect(),
        };
        (!classes.is_empty()).then(|| PhpString::from(classes.join(&b' ')))
    }

    /// `mergeInto()`: this list after `$previous`, without the classes of
    /// `$previous` whose merge key this list also has.
    pub fn merge_into(&self, previous: &Value) -> Result<Self, Error> {
        let list = previous
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>());
        let Some(list) = list else {
            let raw = to_raw_item(previous, "merged into")?;
            let items = raw.into_iter().chain(self.items());
            return Ok(Self(Content::Items(items.collect())));
        };
        if let (Content::Classes(previous), Content::Classes(classes)) = (&list.0, &self.0) {
            let overridden: HashSet<&String> = classes.values().collect();
            let mut merged: Classes = previous
                .iter()
                .filter(|(_, key)| !overridden.contains(key))
                .map(|(class, key)| (class.clone(), key.clone()))
                .collect();
            for (class, key) in classes {
                merged.entry(class.clone()).or_insert_with(|| key.clone());
            }
            return Ok(Self::new(merged));
        }
        let items = self.items();
        let overridden: HashSet<&String> = items
            .iter()
            .filter_map(|item| match item {
                // `array_filter()` drops the falsy keys
                Item::Class(_, key) if !key.is_empty() && key != "0" => Some(key),
                _ => None,
            })
            .collect();
        let mut merged = list.items();
        merged.retain(|item| match item {
            Item::Class(_, key) => !overridden.contains(key),
            Item::Raw(_) => true,
        });
        merged.extend(items);
        Ok(Self(Content::Items(merged)))
    }

    /// `appendFrom()`: this list, then the string `$newValue`.
    pub fn append_from(&self, new_value: &Value) -> Result<Self, Error> {
        let mut items = self.items();
        items.extend(to_raw_item(new_value, "appended to")?);
        Ok(Self(Content::Items(items)))
    }

    /// `items()`.
    fn items(&self) -> Vec<Item> {
        match &self.0 {
            Content::Classes(classes) => classes
                .iter()
                .map(|(class, key)| Item::Class(class.clone(), key.clone()))
                .collect(),
            Content::Items(items) => items.clone(),
        }
    }
}

/// `toRawItems()`.
fn to_raw_item(value: &Value, action: &str) -> Result<Option<Item>, Error> {
    let string = match value {
        Value::Null | Value::Bool(false) => return Ok(None),
        Value::String(string) => Some(string.clone()),
        Value::Object(object) => object.to_php_string(),
        _ => None,
    };
    let Some(string) = string else {
        return Err(Error::runtime(
            format!(
                "A CssClassList can only be {action} a string, a Stringable or another CssClassList, \"{}\" given.",
                value.debug_type()
            ),
            -1,
            None,
        ));
    };
    Ok((!string.is_empty()).then_some(Item::Raw(string)))
}

impl PhpObject for CssClassList {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            ATTRIBUTE_VALUE_INTERFACE,
            MERGEABLE_INTERFACE,
            "Stringable",
            "JsonSerializable",
        ]
        .iter()
        .any(|interface| interface.eq_ignore_ascii_case(class))
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.get_value().unwrap_or_default())
    }

    fn json_serialize(&self) -> Option<Result<Value, Thrown>> {
        self.to_php_string().map(|string| Ok(Value::String(string)))
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "__toString",
            "getValue",
            "jsonSerialize",
            "mergeInto",
            "appendFrom",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = arguments.first().unwrap_or(&Value::Null);
        let list = |list: Result<Self, Error>| {
            list.map(Value::new_object)
                .map_err(|error| to_thrown(&error))
        };
        Some(match name.to_ascii_lowercase().as_str() {
            "getvalue" => Ok(self.get_value().map_or(Value::Null, Value::String)),
            "__tostring" | "jsonserialize" => {
                Ok(Value::String(self.get_value().unwrap_or_default()))
            }
            "mergeinto" => list(self.merge_into(argument)),
            "appendfrom" => list(self.append_from(argument)),
            _ => return None,
        })
    }
}
